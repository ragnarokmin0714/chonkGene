//! The settings window (PLAN §3.2): its own process, on Slint. It reads the
//! saves, and sends every change to the pet process, which owns the files.
//! If the pets are not running, it writes the files itself.

use chonkgene_core::i18n::{Lang, tr, trf};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chonkgene_core::Zone;
use chonkgene_core::anim::{Animator, Expression};
use chonkgene_core::mind::XP_PER_LEVEL;
use chonkgene_core::pastime::Pastime;
use chonkgene_core::play::Scene;
use chonkgene_core::skit::Spell;
use chonkgene_core::skit::SpellTime;
use chonkgene_core::sound::Sound;
use chonkgene_core::species::{Form, HAIRDOS, HumanLook, Species};
use chonkgene_core::switch::{Notice, Reach, Switch, Together, Touch};
use chonkgene_render::sprites::{Variant, render_one};
use chonkgene_render::{KEYS, Renderer};
use chonkgene_rig::{Gaze, Model};
use slint::{
    Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer,
    TimerMode, VecModel,
};

use crate::brand;
use crate::colors::{self, CUSTOM, Row};
use crate::ipc::{self, Msg};
use crate::kinds::Kinds;
use crate::lines::{MAX_NAME, MAX_YOU};
use crate::petting::{self, Petting};
use crate::sounds::{self, Sounds};
use crate::store::{
    self, DataDir, FormLock, Off, PetSave, Pets, ROTATE_CHOICES, Room, Settings, half_hour,
    species_gaze,
};
use crate::tryout;
use crate::turn::Turn;

slint::include_modules!();

/// The preview's timer ticks this often; a frame is drawn when the pet
/// needs one, at [`PREVIEW_FPS`] or as fast as its renderer asks (up to
/// 60). It was a fixed 10 fps stepping a fixed tenth of a second, a frame
/// late (Roger's sixteenth pass, item 2: the motion lagged).
const PREVIEW_TICK: Duration = Duration::from_micros(16_667);
const PREVIEW_FPS: u32 = 30;
const SEND_EVERY: Duration = Duration::from_millis(150);
/// After we call a pet out or send one to rest, the pets' file is left
/// unread for who is out this long (the pet process saves it at once on
/// the message; this covers a busy moment).
const DESK_SETTLE: Duration = Duration::from_secs(2);

/// A coat's name under its dot: by species first (the sand cat's and the
/// red panda's showed as 其他 until 2026-12-04, and `pale` and `grey` are
/// different coats on different pets), then by name.
fn coat_label(species: Species, coat: &str) -> &'static str {
    match (species, coat) {
        (Species::SandCat, "sand") => return tr("沙色"),
        (Species::SandCat, "pale") => return tr("淡色"),
        (Species::SandCat, "dusk") => return tr("黃昏"),
        (Species::SandCat, "grey") => return tr("灰沙"),
        (Species::RedPanda, "maple") => return tr("楓紅"),
        (Species::RedPanda, "chestnut") => return tr("栗褐"),
        (Species::RedPanda, "pale") => return tr("淡金"),
        (Species::Penguin, "grey") => return tr("灰毛球"),
        (Species::Penguin, "pale") => return tr("淺灰"),
        (Species::Penguin, "smoky") => return tr("煙灰"),
        (Species::Penguin, "plush") => return tr("娃娃"),
        (Species::Penguin, "blue") => return tr("藍色"),
        (Species::LongTail, "snow") => return tr("雪白"),
        (Species::LongTail, "cream") => return tr("奶油"),
        (Species::LongTail, "brow") => return tr("黑眉"),
        (Species::GuineaPig, "tricolor") => return tr("三色"),
        (Species::GuineaPig, "caramel") => return tr("焦糖"),
        (Species::GuineaPig, "dutch") => return tr("黑白"),
        (Species::Capybara, "brown") => return tr("原色"),
        (Species::Capybara, "sand") => return tr("淺棕"),
        (Species::Capybara, "cocoa") => return tr("可可"),
        (Species::Panda, "classic") => return tr("黑白"),
        (Species::Panda, "brown") => return tr("棕白"),
        (Species::Panda, "cream") => return tr("奶油"),
        (Species::BlackBear, "black") => return tr("黑色"),
        (Species::BlackBear, "cocoa") => return tr("可可"),
        (Species::BlackBear, "grey") => return tr("暖灰"),
        (Species::Koala, "taro") => return tr("芋泥"),
        (Species::Koala, "silver") => return tr("銀灰"),
        (Species::Koala, "milktea") => return tr("奶茶"),
        (Species::Rabbit, "fawn") => return tr("奶茶"),
        (Species::Rabbit, "white") => return tr("雪白"),
        (Species::Rabbit, "grey") => return tr("灰兔"),
        (Species::SeaOtter, "brown") => return tr("原色"),
        (Species::SeaOtter, "silver") => return tr("銀臉"),
        (Species::SeaOtter, "caramel") => return tr("焦糖"),
        _ => {}
    }
    match coat {
        "red" => tr("赤柴"),
        "black" => tr("黑色"),
        "sesame" => tr("胡麻"),
        "white" => tr("白色"),
        "milktea" => tr("奶茶"),
        "orangewhite" => tr("橘白"),
        "orange" => tr("橘色"),
        "grey" => tr("灰色"),
        "bluegrey" => tr("藍灰"),
        "cream" => tr("奶油"),
        "silver" => tr("銀虎斑"),
        "brown" => tr("褐色"),
        "snowy" => tr("雪白"),
        "yellow" => tr("黃色"),
        "silkie" => tr("烏骨"),
        // The fox's (金色 and 夜色 showed as 其他 until 2026-11-16).
        "gold" => tr("金色"),
        "night" => tr("夜色"),
        "snow" => tr("雪狐"),
        _ => tr("其他"),
    }
}

/// A hair colour's name in 髮色.
fn hair_label(hair: &str) -> &'static str {
    match hair {
        "red" => tr("紅色"),
        "gold" => tr("金色"),
        "night" => tr("夜色"),
        _ => tr("白色"),
    }
}

/// A colour row's name.
fn row_label(row: Row) -> &'static str {
    match row {
        Row::Hair => tr("髮色"),
        Row::Tails => tr("尾巴"),
        Row::Seal => tr("咒印"),
        Row::Spell => tr("法術"),
        Row::Aura => tr("護體魔力"),
        Row::Monocle => tr("鏡框"),
        Row::Mortarboard => tr("學士帽"),
        Row::Tassel => tr("流蘇"),
        Row::BowTie => tr("領結"),
    }
}

/// A worn colour row's preset's name (see `colors::Row::presets`).
fn worn_label(id: &str) -> &'static str {
    match id {
        "silver" => tr("銀色"),
        "rose" => tr("玫瑰金"),
        "black" => tr("黑色"),
        "navy" => tr("深藍"),
        "wine" => tr("酒紅"),
        "forest" => tr("墨綠"),
        "red" => tr("紅色"),
        "blue" => tr("藍色"),
        "white" => tr("白色"),
        "green" => tr("綠色"),
        "pink" => tr("粉紅"),
        _ => tr("其他"),
    }
}

/// The colour rows for `p`: the fox's (PLAN §8, Roger's twenty-eighth
/// pass, item 5: her hair where she has a human form here, then her tails,
/// seal, magic and light while casting), then those of what its form
/// wears (the forty-second, item 5: the owl's monocle, and its
/// mortarboard, tassel and bow tie as a scholar); none for a pet wearing
/// nothing.
fn paint_rows(st: &State, p: &PetSave) -> Vec<Row> {
    let fox = match p.species() {
        Some(s) if s == Species::Fox => Row::FOX
            .into_iter()
            .filter(|&r| r != Row::Hair || has_human(s))
            .collect(),
        _ => Vec::new(),
    };
    fox.into_iter()
        .chain(Row::WORN)
        .filter(|&r| paint_model(st, p, r).is_some_and(|m| r.on(&m)))
        .collect()
}

/// What the colour rows' hint says: what the fox's magic rows are; none
/// under worn ones.
fn paint_hint(rows: &[Row]) -> &'static str {
    if rows.contains(&Row::Spell) {
        tr("法術是牠施在大家身上的魔法；護體魔力是牠施法時身上的光。")
    } else {
        ""
    }
}

/// The model a colour row's dots are read off: her human form's for her
/// hair, her four-legged one's (or her only one) for the rest.
fn paint_model(st: &State, p: &PetSave, row: Row) -> Option<Arc<Model>> {
    let species = p.species()?;
    if row == Row::Hair {
        return chonkgene_render::skin::human_look_model(species.id(), p.human_look())
            .ok()
            .map(Arc::new);
    }
    let kind = st.kinds.get(species, p.form());
    Some(kind.quad.clone().unwrap_or_else(|| Arc::clone(&kind.model)))
}

/// Show the selected pet's colour rows, and the picker's state.
fn show_paint(ui: &SettingsWindow, st: &mut State) {
    let Some(p) = st.pet().cloned() else {
        st.paint = Vec::new();
        ui.set_paint_rows(ModelRc::default());
        ui.set_paint_hint("".into());
        return;
    };
    let rows = paint_rows(st, &p);
    if st.paint_unfolded.is_some_and(|r| !rows.contains(&r)) {
        st.paint_unfolded = None;
    }
    // The picker shows only inside the row opened.
    if st.paint_open != st.paint_unfolded {
        st.paint_open = None;
    }
    let shown: Vec<PaintRow> = rows
        .iter()
        .filter_map(|&row| {
            let model = paint_model(st, &p, row)?;
            let dots: Vec<CoatRow> = colors::dots(row, &model, &p.coat)
                .into_iter()
                .map(|d| CoatRow {
                    label: match (d.id.as_str(), row) {
                        ("", r) if r.worn() => tr("預設"),
                        ("", _) => tr("跟毛色"),
                        (id, Row::Hair) => hair_label(id),
                        (id, r) if r.worn() => worn_label(id),
                        (id, _) => p.species().map_or(tr("其他"), |s| coat_label(s, id)),
                    }
                    .into(),
                    main: color(d.colors[0]),
                    light: color(d.colors[1]),
                    id: d.id.into(),
                })
                .collect();
            // A pick no longer offered is 「跟毛色」.
            let picked = row.picked(&p);
            let known = picked == CUSTOM || dots.iter().any(|d| d.id.as_str() == picked);
            let own = row.own(&p).map(|c| row.worked_out(c));
            let picked = if known { picked } else { "" };
            // What it shows folded: the dot picked, or her own colour.
            let (now_label, now_main, now_light) = match own.filter(|_| picked == CUSTOM) {
                Some(c) => (tr("自訂").into(), color(c[0]), color(c[1])),
                None => dots
                    .iter()
                    .find(|d| d.id.as_str() == picked)
                    .map(|d| (d.label.clone(), d.main, d.light))
                    .unwrap_or_default(),
            };
            Some(PaintRow {
                label: row_label(row).into(),
                dots: ModelRc::new(VecModel::from(dots)),
                picked: picked.into(),
                own: color(own.map_or([0; 4], |c| c[0])),
                own_light: color(own.map_or([0; 4], |c| c[1])),
                has_own: own.is_some(),
                now_label,
                now_main,
                now_light,
            })
        })
        .collect();
    ui.set_paint_rows(ModelRc::new(VecModel::from(shown)));
    ui.set_paint_hint(paint_hint(&rows).into());
    let index = |r: Option<Row>| {
        r.and_then(|r| rows.iter().position(|&x| x == r))
            .map_or(-1, |i| i as i32)
    };
    ui.set_paint_unfolded(index(st.paint_unfolded));
    ui.set_paint_open(
        st.paint_open
            .and_then(|r| rows.iter().position(|&x| x == r))
            .map_or(-1, |i| i as i32),
    );
    let (h, l) = st.pick;
    ui.set_pick_hue(h);
    ui.set_pick_light(l);
    ui.set_pick_dark(color(colors::hue_light(h, 0.0)));
    ui.set_pick_mid(color(colors::hue_light(h, 0.5)));
    ui.set_pick_pale(color(colors::hue_light(h, 1.0)));
    st.paint = rows;
}

/// A colour row changed on the selected pet: shown, and the preview in its
/// new colours (as fast as its bake allows, as on the desktop).
/// Her colours changed (`f`), shown in the preview; `settled`: not
/// mid-drag on a picker, so the 眼神 faces (her seal shows on them) are
/// drawn again too.
fn repaint(ui: &SettingsWindow, st: &mut State, settled: bool, f: impl FnOnce(&mut PetSave)) {
    edit(ui, st, f);
    show_paint(ui, st);
    let Some(p) = st.pet().cloned() else {
        return;
    };
    if settled {
        show_gazes(ui, st, &p);
        show_forms(ui, st, &p);
    }
    let mesh = pet_mesh(st, &p).map(|(m, _)| m);
    let painted = st
        .preview
        .as_mut()
        .filter(|pv| pv.pet == p.id)
        .zip(mesh)
        .is_some_and(|(pv, mesh)| pv.renderer.repaint(mesh));
    if !painted {
        make_preview(st, &p);
    }
}

/// Whether the fox can take her human form in this window's preview (and
/// so on the desktop): only where there is a real GPU.
fn has_human(species: Species) -> bool {
    species == Species::Fox && chonkgene_render::shared_gpu().is_some()
}

fn blurb(s: Species) -> &'static str {
    match s {
        Species::Shiba => tr("固執又愛笑，被戳會翻肚。"),
        Species::Munchkin => tr("腿短但很努力，常常跳不上去。"),
        Species::Fold => tr("高冷系，戳多了會厭世。"),
        Species::Owl => tr("白天打瞌睡，晚上最有精神。"),
        Species::Chick => tr("好奇又急性子，什麼都想啄一下。"),
        Species::Duck => tr("慢半拍，喜歡跟在別人後面走。"),
        Species::Fox => tr("愛惡作劇的小狐仙，坐下會開屏。"),
        Species::SandCat => tr("看起來很兇，其實超小。"),
        Species::RedPanda => tr("愛睡覺，生氣會站起來舉手嚇你。"),
        Species::Penguin => tr("搖搖擺擺走路，趴下就滑出去。"),
        Species::LongTail => tr("圓滾滾的雪糰子，愛擠成一排。"),
        Species::GuineaPig => tr("一嚇就定格，開心會原地跳。"),
        Species::Capybara => tr("什麼都不在意，頭上頂柚子。"),
        Species::Panda => tr("超懶，動不動就躺平喊累。"),
        Species::BlackBear => tr("胸前有月牙，會站起來張望。"),
        Species::Koala => tr("一天睡二十小時，最愛抱緊緊。"),
        Species::Rabbit => tr("開心會跳起來，生氣會跺腳。"),
        Species::SeaOtter => tr("愛仰著漂，在肚子上敲貝殼。"),
    }
}

fn tint(s: Species) -> Color {
    let (r, g, b) = match s {
        Species::Shiba => (0xFF, 0xE7, 0xD3),
        Species::Munchkin => (0xF7, 0xEB, 0xDD),
        Species::Fold => (0xE6, 0xE9, 0xF5),
        Species::Owl => (0xF1, 0xE6, 0xD8),
        Species::Chick => (0xFF, 0xF3, 0xC9),
        Species::Duck => (0xE1, 0xF0, 0xF5),
        Species::Fox => (0xFF, 0xEC, 0xF0),
        Species::SandCat => (0xFB, 0xEF, 0xD9),
        Species::RedPanda => (0xFF, 0xE9, 0xDC),
        Species::Penguin => (0xE4, 0xEC, 0xF6),
        Species::LongTail => (0xEE, 0xF2, 0xF8),
        Species::GuineaPig => (0xFF, 0xEE, 0xDE),
        Species::Capybara => (0xF3, 0xE8, 0xDA),
        Species::Panda => (0xF0, 0xF1, 0xEE),
        Species::BlackBear => (0xEE, 0xE8, 0xE4),
        Species::Koala => (0xEE, 0xEA, 0xF4),
        Species::Rabbit => (0xFB, 0xEE, 0xDE),
        Species::SeaOtter => (0xE6, 0xEE, 0xF4),
    };
    Color::from_rgb_u8(r, g, b)
}

/// What the pet says in the preview at each body snap point (mockup, PLAN §1.9).
fn body_line(s: Species, chonk: f32) -> &'static str {
    let stop = if chonk < 0.17 {
        0
    } else if chonk < 0.5 {
        1
    } else if chonk < 0.83 {
        2
    } else {
        3
    };
    let lines: [&'static str; 4] = match s {
        Species::Fold => [
            tr("……還不錯。"),
            tr("……剛好。"),
            tr("……你什麼都沒看到。"),
            tr("……我只是毛多。"),
        ],
        Species::Duck => [
            tr("……輕飄飄，呱。"),
            tr("剛剛好，呱。"),
            tr("……變圓了？呱。"),
            tr("……麻糬，呱。"),
        ],
        Species::Chick => [
            tr("啾！好輕！"),
            tr("啾～剛剛好"),
            tr("啾？肚子變大了？"),
            tr("啾！我是麻糬！"),
        ],
        Species::Owl => [
            tr("咕，身輕如燕。"),
            tr("咕咕，剛剛好。"),
            tr("咕？好像變圓了"),
            tr("咕……麻糬咕。"),
        ],
        Species::Munchkin => [
            tr("好輕喔！"),
            tr("剛剛好～"),
            tr("肚子……變大了？"),
            tr("我變成麻糬了……"),
        ],
        Species::Shiba => [
            tr("身輕如燕！"),
            tr("剛剛好的肉肉～"),
            tr("肚子好像變大了？"),
            tr("我是一顆麻糬。"),
        ],
        Species::Fox => [
            tr("輕飄飄，像一陣風～"),
            tr("剛剛好，嘻嘻"),
            tr("尾巴……變胖了？"),
            tr("九條尾巴的麻糬！"),
        ],
        Species::SandCat => [
            tr("哼，輕巧的獵人。"),
            tr("剛剛好，很兇的。"),
            tr("是毛！是毛啦！"),
            tr("沙漠麻糬……哈——！"),
        ],
        Species::RedPanda => [
            tr("輕輕的，爬樹剛好。"),
            tr("剛剛好，尾巴最蓬。"),
            tr("是尾巴蓬！不是胖！"),
            tr("楓糖麻糬……呼……"),
        ],
        Species::Penguin => [
            tr("輕輕的，滑得好遠！"),
            tr("剛剛好，毛毛的～"),
            tr("是絨毛！冬天要穿的！"),
            tr("企鵝麻糬……站不起來了……"),
        ],
        Species::LongTail => [
            tr("輕飄飄，風一吹就飛走～"),
            tr("剛剛好，圓滾滾～"),
            tr("是羽毛！冬天會膨起來！"),
            tr("雪球麻糬……飛不動了……"),
        ],
        Species::GuineaPig => [
            tr("輕輕的，跳好高！"),
            tr("剛剛好，圓圓的～"),
            tr("是毛蓬！不是胖！"),
            tr("布丁麻糬……滾不動了……"),
        ],
        Species::Capybara => [
            tr("輕輕的……也好。"),
            tr("剛剛好……嗯——"),
            tr("胖……也沒關係啦。"),
            tr("水豚麻糬……泡湯去……"),
        ],
        Species::Panda => [
            tr("輕輕的……還是想躺。"),
            tr("剛剛好……躺平剛好。"),
            tr("是圓！熊貓本來就圓！"),
            tr("熊貓麻糬……躺平了……"),
        ],
        Species::BlackBear => [
            tr("輕輕的，爬樹剛好！"),
            tr("剛剛好，很壯喔！"),
            tr("秋天要多吃嘛！"),
            tr("黑糖麻糬……呼……嚕……"),
        ],
        Species::Koala => [
            tr("輕輕的……好抱。"),
            tr("剛剛好……呼……"),
            tr("是毛毛！很蓬的！"),
            tr("芋泥麻糬……睡著了……"),
        ],
        Species::Rabbit => [
            tr("輕輕的，跳好遠！"),
            tr("剛剛好，圓滾滾！"),
            tr("是冬毛！不是胖！"),
            tr("麻糬兔……跳不動了……"),
        ],
        Species::SeaOtter => [
            tr("輕輕的，漂得好高！"),
            tr("剛剛好，毛很厚！"),
            tr("是毛！很保暖的！"),
            tr("貝果麻糬……漂不動了……"),
        ],
    };
    lines[stop]
}

fn color(c: [u8; 4]) -> Color {
    Color::from_argb_u8(c[3], c[0], c[1], c[2])
}

fn image(pm: &tiny_skia::Pixmap) -> Image {
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pm.data(), pm.width(), pm.height());
    Image::from_rgba8_premultiplied(buf)
}

/// The 「自訂」 dot before a colour is made: a round soft rainbow, `px`
/// across (drawn here: the software renderer draws a gradient's corners
/// square).
fn rainbow(px: u32) -> Option<Image> {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    const STOPS: [[f32; 3]; 6] = [
        [255.0, 154.0, 174.0],
        [255.0, 211.0, 110.0],
        [181.0, 227.0, 161.0],
        [169.0, 218.0, 248.0],
        [201.0, 164.0, 232.0],
        [255.0, 154.0, 174.0],
    ];
    let mut pm = Pixmap::new(px, px)?;
    let r = px as f32 / 2.0;
    let mut circle = PathBuilder::new();
    circle.push_circle(r, r, r - 0.5);
    let clip = {
        let mut mask = tiny_skia::Mask::new(px, px)?;
        mask.fill_path(
            &circle.finish()?,
            FillRule::Winding,
            true,
            Transform::identity(),
        );
        mask
    };
    const WEDGES: usize = 90;
    for k in 0..WEDGES {
        let t = k as f32 / WEDGES as f32;
        let at = t * 5.0;
        let (i, f) = (at as usize, at.fract());
        let c: Vec<u8> = (0..3)
            .map(|j| (STOPS[i][j] + (STOPS[i + 1][j] - STOPS[i][j]) * f) as u8)
            .collect();
        let (a0, a1) = (
            std::f32::consts::TAU * t - std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU * (t + 1.5 / WEDGES as f32) - std::f32::consts::FRAC_PI_2,
        );
        let mut wedge = PathBuilder::new();
        wedge.move_to(r, r);
        wedge.line_to(r + 2.0 * r * a0.cos(), r + 2.0 * r * a0.sin());
        wedge.line_to(r + 2.0 * r * a1.cos(), r + 2.0 * r * a1.sin());
        wedge.close();
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        pm.fill_path(
            &wedge.finish()?,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            Some(&clip),
        );
    }
    Some(image(&pm))
}

/// A small sitting portrait for the adoption list, in the coat at `coat`,
/// rendered now: six of them take well under 0.1 s on all cores.
fn portrait(model: &Model, coat: usize) -> Image {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let variant = Variant {
        coat,
        chonk: 0.33,
        scale: 0.6,
        // As it will look once adopted.
        gaze: Species::from_id(&model.species).map_or_else(Default::default, species_gaze),
    };
    let s = render_one(model, variant, KEYS[0], threads);
    tiny_skia::IntSize::from_wh(s.width, s.height)
        .and_then(|size| tiny_skia::Pixmap::from_vec(s.rgba, size))
        .map(|pm| image(&pm))
        .unwrap_or_default()
}

/// Shows species `s` on its adoption card in the coat at `coat`.
fn set_portrait(ui: &SettingsWindow, st: &State, s: Species, coat: usize) {
    use slint::Model as _;
    let rows = ui.get_species();
    let Some(i) = Species::ALL.iter().position(|&k| k == s) else {
        return;
    };
    if let Some(mut row) = rows.row_data(i) {
        row.portrait = portrait(&st.kinds.first(s).model, coat);
        rows.set_row_data(i, row);
    }
}

struct Preview {
    pet: u64,
    /// The 「造型」 it was made in.
    form: Form,
    /// Turned round by hand or by 「轉一圈」 (360°).
    turn: Turn,
    /// The mouse down on it, poking it or turning it round.
    grab: Option<Grab>,
    /// The face it makes for a sound played from the 聲音 row, until then.
    acting: Option<Instant>,
    /// What it plays from 「試試看」, and the picture it is drawn into with
    /// its effects.
    trying: Option<tryout::Playing>,
    /// In 「試試看」, touched as on the desktop (its 摸摸): your mouse on
    /// it, the 摸摸 tab's buttons.
    petting: Option<Petting>,
    /// The preview's own line, while its words in 「試試看」 are shown in
    /// its place.
    page_line: Option<SharedString>,
    canvas: Option<tiny_skia::Pixmap>,
    renderer: Renderer,
    anim: Animator,
    /// When the last frame was drawn: the animator steps by the time
    /// really passed since.
    drawn: Instant,
    /// 縮放檢視: zoomed in, and where.
    view: View,
    /// How much bigger it is shown than on the pet's page: larger in
    /// 「試試看」 ([`PLAYROOM_ENLARGE`]), so drawn sharper for it.
    enlarge: f32,
    /// The scale its renderer draws at (1.0 = 100%), and when it is to be
    /// made again at the scale the zoom wants (a moment after the last
    /// change: see [`render_scale`]).
    scale: f32,
    rescale_at: Option<Instant>,
    /// Made again at another scale, drawing, shown once it can be seen
    /// (till then the old one is: no blank frame).
    next: Option<(Renderer, f32)>,
}

/// The preview zoomed in (縮放檢視, Roger's forty-first pass): how many
/// times bigger than fitted, and where the zoomed picture's top left sits
/// in the preview's box (logical pixels, 0 or less: the box stays
/// covered).
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f32,
    at: (f32, f32),
}

/// As close as the preview zooms, and how much a step (a wheel notch, the
/// ＋ button) zooms.
const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEP: f32 = 1.25;

impl View {
    const FIT: View = View {
        zoom: 1.0,
        at: (0.0, 0.0),
    };

    /// Zoomed `k` times more (1 … [`ZOOM_MAX`]), the point `about` of the
    /// box (`size`) staying where it is.
    fn zoomed(self, k: f32, about: (f32, f32), size: (f32, f32)) -> View {
        let zoom = (self.zoom * k).clamp(1.0, ZOOM_MAX);
        let r = zoom / self.zoom;
        View {
            zoom,
            at: (
                about.0 - (about.0 - self.at.0) * r,
                about.1 - (about.1 - self.at.1) * r,
            ),
        }
        .kept_in(size)
    }

    /// Moved by `d` (logical pixels).
    fn panned(self, d: (f32, f32), size: (f32, f32)) -> View {
        View {
            at: (self.at.0 + d.0, self.at.1 + d.1),
            ..self
        }
        .kept_in(size)
    }

    /// The box `size` still covered by the zoomed picture's own box.
    fn kept_in(self, size: (f32, f32)) -> View {
        let low = (size.0 * (1.0 - self.zoom), size.1 * (1.0 - self.zoom));
        View {
            at: (self.at.0.clamp(low.0, 0.0), self.at.1.clamp(low.1, 0.0)),
            ..self
        }
    }

    /// Where `p` on the box is on the picture's box unzoomed.
    fn unzoom(self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.at.0) / self.zoom, (p.1 - self.at.1) / self.zoom)
    }

    /// Zoomed `k` times more with `p` (on the picture's box unzoomed)
    /// brought to the middle, as far as the box stays covered.
    fn centred(self, k: f32, p: (f32, f32), size: (f32, f32)) -> View {
        let zoom = (self.zoom * k).clamp(1.0, ZOOM_MAX);
        View {
            zoom,
            at: (0.5 * size.0 - p.0 * zoom, 0.5 * size.1 - p.1 * zoom),
        }
        .kept_in(size)
    }
}

/// What ＋ and － zoom in on, on picture `pm` (its pixels): the pet's
/// upper middle (across the middle of what is drawn, 30% of the way down
/// it), where its face mostly is; none while nothing is drawn. Found
/// from the picture itself: the renderer's top of the head did not
/// always match it.
fn pet_point(pm: &tiny_skia::Pixmap) -> Option<(f32, f32)> {
    let (w, h) = (pm.width(), pm.height());
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (i, px) in pm.pixels().iter().enumerate() {
        if px.alpha() > 128 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    (x0 <= x1).then(|| (0.5 * (x0 + x1) as f32, y0 as f32 + 0.3 * (y1 - y0) as f32))
}

/// Where `p` (on a picture `pic` pixels, drawn fitted and centred) is on
/// the preview's box (`size`) unzoomed.
fn box_point(pic: (u32, u32), p: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    let (w, h) = (pic.0.max(1) as f32, pic.1.max(1) as f32);
    let k = (size.0 / w).min(size.1 / h);
    (
        0.5 * (size.0 - w * k) + p.0 * k,
        0.5 * (size.1 - h * k) + p.1 * k,
    )
}

/// How much bigger 「試試看」's preview is than the page's (settings.slint:
/// its picture 268 × 270 against 208 × 220).
const PLAYROOM_ENLARGE: f32 = 1.25;

/// The scale the preview's renderer draws at for `zoom` in a window
/// scaled `window` times: sharp zoomed in, in halves (each another
/// renderer), at most 3 (a big picture each frame); 1.0, as before the
/// zoom, at none. Sprites (no GPU) stay at 1.0: theirs are drawn ahead.
fn render_scale(zoom: f32, window: f32, gpu: bool) -> f32 {
    if !gpu || zoom <= 1.0 {
        return 1.0;
    }
    ((zoom * window * 2.0).ceil() / 2.0).clamp(1.0, 3.0)
}

/// The mouse down on the preview (see [`preview_down`]).
#[derive(Clone, Copy, Debug)]
struct Grab {
    /// On the pet, poking it there (till it is dragged too far: then it
    /// turns it round).
    poke: Option<Zone>,
    /// Moving the zoomed picture about (the right button) instead.
    pan: bool,
    /// Where it came down and where it is now, and the picture's size
    /// (logical pixels).
    from: (f32, f32),
    last_x: f32,
    last_y: f32,
    size: (f32, f32),
}

struct State {
    data: DataDir,
    settings: Settings,
    pets: Pets,
    kinds: Kinds,
    selected: Option<u64>,
    /// The cards picked on the adoption page, in the order picked, each
    /// in its coat (Roger's forty-third pass, item 1: several at once).
    adopt_picks: Picks,
    /// Adoptions still to send, one every [`ADOPT_EVERY`], and when the
    /// last went.
    adopt_queue: VecDeque<Msg>,
    adopt_sent: Instant,
    reachable: bool,
    pet_dirty: bool,
    settings_dirty: bool,
    preview: Option<Preview>,
    /// 「固定視角」 on: every pet's preview stays turned where it is let go.
    view_fixed: bool,
    /// When we last moved a pet between 「出場中」 and 「在寵物窩休息」 (or
    /// along one, or made it 常駐): the pets' file is not read back for who
    /// is where until the pet process has saved it.
    desk_at: Instant,
    /// For drawing a name as it is dragged (`chip_image`), and those drawn
    /// (by name, coat, 常駐 and scale).
    face: chonkgene_render::text::Face,
    chips: HashMap<String, (Image, i32)>,
    /// The fox's colour rows shown, in order; the one opened to its dots
    /// (the rest folded, PLAN §8, Roger's thirty-third pass, item 4); the
    /// one whose picker is open (always the one opened); where the picker
    /// stands (hue, lightness, 0 … 1).
    paint: Vec<Row>,
    paint_unfolded: Option<Row>,
    paint_open: Option<Row>,
    pick: (f32, f32),
    /// The 眼神 chips' faces (by `gaze_key`) and the 「造型」 chips'
    /// pictures (by `form_key`).
    gaze_chips: Chips,
    form_chips: Chips,
    look_chips: Chips,
    /// Playing the 聲音 row's sounds: opened the first time one is asked
    /// for.
    sounds: Option<Sounds>,
}

impl State {
    fn pet(&self) -> Option<&PetSave> {
        self.pets.pets.iter().find(|p| Some(p.id) == self.selected)
    }

    fn pet_mut(&mut self) -> Option<&mut PetSave> {
        let id = self.selected;
        self.pets.pets.iter_mut().find(|p| Some(p.id) == id)
    }

    /// Species `s`'s coats in `form` (each form has its own colours, by
    /// the same names).
    fn coats(&self, s: Species, form: Form) -> Vec<(String, [u8; 4], [u8; 4])> {
        self.kinds
            .get(s, form)
            .model
            .coats
            .iter()
            .map(|c| {
                let (a, b) = c.swatch();
                (c.name.clone(), a, b)
            })
            .collect()
    }

    /// Send a message, or apply it to the files if the pets are not running.
    fn send(&mut self, msg: Msg) {
        if self.reachable && ipc::send(&msg).is_ok() {
            return;
        }
        self.reachable = false;
        match msg {
            Msg::Settings(s) => {
                let _ = store::save(&self.data.settings(), &s);
                // The limit may have sent pets to rest or called them out.
                let _ = store::save(&self.data.pets(), &self.pets);
            }
            Msg::Pet(p) => {
                if let Some(old) = self.pets.pets.iter_mut().find(|o| o.id == p.id) {
                    *old = *p;
                }
                let _ = store::save(&self.data.pets(), &self.pets);
            }
            Msg::Adopt {
                species,
                coat,
                rest,
                spare,
            } => {
                if let Some(s) = Species::from_id(&species) {
                    let id = self.pets.next_id;
                    self.pets.next_id += 1;
                    let save = PetSave::adopt(id, s, &coat, &mut fastrand::Rng::new());
                    if rest {
                        self.pets.adopt_resting(save);
                    } else if self
                        .pets
                        .adopt(save, self.settings.on_desktop, spare as usize)
                        == Room::Over
                    {
                        self.settings.on_desktop = self.pets.out() as u32;
                        let _ = store::save(&self.data.settings(), &self.settings);
                    }
                    let _ = store::save(&self.data.pets(), &self.pets);
                }
            }
            // Already done to our list (`on_pet_dropped`, `on_pin_pet`),
            // the limit too.
            Msg::Roster(_) => {
                let _ = store::save(&self.data.settings(), &self.settings);
                let _ = store::save(&self.data.pets(), &self.pets);
            }
            Msg::Release(id) => {
                self.pets.pets.retain(|p| p.id != id);
                let _ = store::save(&self.data.pets(), &self.pets);
            }
            // The sizes are already ours (`on_size_all_picked`).
            Msg::SizeAll(_) => {
                let _ = store::save(&self.data.pets(), &self.pets);
            }
            _ => {}
        }
    }

    fn send_settings(&mut self) {
        let s = self.settings.clone();
        self.send(Msg::Settings(Box::new(s)));
    }
}

/// 「隨機輪班」's choice for `minutes`: the nearest of [`ROTATE_CHOICES`]
/// (a hand-edited number shows as the closest), off only for 0.
fn rotate_index(minutes: u32) -> i32 {
    if minutes == 0 {
        return 0;
    }
    (1..ROTATE_CHOICES.len())
        .min_by_key(|&i| ROTATE_CHOICES[i].abs_diff(minutes))
        .unwrap_or(0) as i32
}

/// Both lists of names: 「出場中」 (out on the desktop, in order) and
/// 「在寵物窩休息」, each name with its picture for dragging. With the same
/// pets in the same places, the rows are updated where they changed rather
/// than made anew: a new row is a new name under the mouse, and Slint then
/// counts a click on it as a first click (picking a pet broke the
/// double-click that makes it 常駐).
fn show_rows(ui: &SettingsWindow, st: &mut State) {
    let scale = ui.window().scale_factor();
    let (mut desk, mut den) = (Vec::new(), Vec::new());
    for p in &st.pets.pets {
        let Some(kind) = st.kinds.of(p) else { continue };
        let model = &kind.model;
        let (dot, ring) = model.coats[model.coat(&p.coat).unwrap_or(0)].swatch();
        let key = format!("{}|{dot:?}|{ring:?}|{}|{scale}", p.name, p.pinned);
        let (chip, hot) = match st.chips.get(&key) {
            Some(c) => c.clone(),
            None => {
                let c = chip_image(&mut st.face, &p.name, dot, ring, p.pinned, scale);
                st.chips.insert(key, c.clone());
                c
            }
        };
        let row = PetRow {
            id: p.id.to_string().into(),
            name: p.name.clone().into(),
            dot: color(dot),
            ring: color(ring),
            pinned: p.pinned,
            chip,
            hot,
        };
        if p.on_desktop {
            desk.push(row);
        } else {
            den.push(row);
        }
    }
    let put = |model: ModelRc<PetRow>, rows: Vec<PetRow>, set: &dyn Fn(ModelRc<PetRow>)| {
        use slint::Model as _;
        let same = model.row_count() == rows.len()
            && rows
                .iter()
                .enumerate()
                .all(|(i, r)| model.row_data(i).is_some_and(|o| o.id == r.id));
        match model.as_any().downcast_ref::<VecModel<PetRow>>() {
            Some(vec) if same => {
                for (i, r) in rows.into_iter().enumerate() {
                    let old = vec.row_data(i);
                    let changed = old.is_none_or(|o| {
                        (o.name.as_str(), o.dot, o.ring, o.pinned, o.hot)
                            != (r.name.as_str(), r.dot, r.ring, r.pinned, r.hot)
                    });
                    if changed {
                        vec.set_row_data(i, r);
                    }
                }
            }
            Some(vec) => vec.set_vec(rows),
            None => set(ModelRc::new(VecModel::from(rows))),
        }
    };
    put(ui.get_desk_pets(), desk, &|m| ui.set_desk_pets(m));
    put(ui.get_den_pets(), den, &|m| ui.set_den_pets(m));
}

/// A pet's name as `PetChip` draws it (picked, lifted a little with a soft
/// shadow), at `scale` device pixels a point, for under the cursor while it
/// is dragged; and where the cursor holds it (the dot's middle), pixels.
fn chip_image(
    face: &mut chonkgene_render::text::Face,
    name: &str,
    dot: [u8; 4],
    ring: [u8; 4],
    pinned: bool,
    scale: f32,
) -> (Image, i32) {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
    const PAD: f32 = 6.0;
    let tag = tr("常駐");
    let (text_w, tag_w) = (face.measure(name, 15.0), face.measure(tag, 12.0));
    let w = text_w + 58.0 + if pinned { tag_w + 20.0 } else { 0.0 };
    let h = 44.0;
    let size = |v: f32| ((v + 2.0 * PAD) * scale).ceil() as u32;
    let Some(mut pm) = Pixmap::new(size(w), size(h)) else {
        return (Image::default(), 0);
    };
    let ts = Transform::from_scale(scale, scale).pre_translate(PAD, PAD);
    let fill = |c: [u8; 4]| {
        let mut p = Paint::default();
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p.anti_alias = true;
        p
    };
    let pill = |x: f32, y: f32, w: f32, h: f32| {
        let r = h / 2.0;
        let mut pb = PathBuilder::new();
        pb.push_rect(Rect::from_xywh(x + r, y, (w - 2.0 * r).max(0.0), h)?);
        pb.push_circle(x + r, y + r, r);
        pb.push_circle(x + w - r, y + r, r);
        pb.finish()
    };
    let rounded = |x: f32, y: f32, w: f32, h: f32| {
        // A rounded rectangle drawn as one outline, for the border.
        let r = h / 2.0;
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.quad_to(x + w, y, x + w, y + r);
        pb.quad_to(x + w, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.quad_to(x, y + h, x, y + r);
        pb.quad_to(x, y, x + r, y);
        pb.close();
        pb.finish()
    };
    // A soft shadow under it: lifted.
    for k in 0..4 {
        let g = k as f32;
        if let Some(p) = pill(-g + 1.0, -g + 3.0, w + 2.0 * g - 2.0, h + 2.0 * g - 2.0) {
            pm.fill_path(
                &p,
                &fill([0xE0, 0x8A, 0x4E, 18]),
                FillRule::Winding,
                ts,
                None,
            );
        }
    }
    if let Some(p) = rounded(1.0, 1.0, w - 2.0, h - 2.0) {
        pm.fill_path(
            &p,
            &fill([0xFF, 0xFF, 0xFF, 255]),
            FillRule::Winding,
            ts,
            None,
        );
        let st = Stroke {
            width: 2.0,
            ..Stroke::default()
        };
        pm.stroke_path(&p, &fill([0xD9, 0x77, 0x2F, 255]), &st, ts, None);
    }
    if let Some(p) = PathBuilder::from_circle(22.0, 22.0, 14.0) {
        pm.fill_path(&p, &fill(dot), FillRule::Winding, ts, None);
    }
    // Its lower slice in the ring's colour, inside the dot, as `DotCap`
    // draws it: the circle below 72% of the way down.
    let slice = {
        let (cx, cy, r) = (22.0f32, 22.0f32, 14.0 * 0.96);
        let from = (22.0f32 / 48.0).asin();
        let at = |a: f32| (cx + r * a.cos(), cy + r * a.sin());
        let mut pb = PathBuilder::new();
        let (x, y) = at(from);
        pb.move_to(x, y);
        for k in 1..=24 {
            let (x, y) = at(from + (std::f32::consts::PI - 2.0 * from) * k as f32 / 24.0);
            pb.line_to(x, y);
        }
        pb.close();
        pb.finish()
    };
    if let Some(p) = slice {
        pm.fill_path(&p, &fill(ring), FillRule::Winding, ts, None);
    }
    let baseline = |size: f32, mid: f32, face: &chonkgene_render::text::Face| {
        let (a, d) = face.extent(size);
        mid + (a - d) / 2.0
    };
    // Text drawn in device pixels, so it stays sharp.
    let at = |x: f32, y: f32| ((x + PAD) * scale, (y + PAD) * scale);
    let (x, y) = at(44.0, baseline(15.0, 22.0, face));
    face.draw(
        &mut pm,
        name,
        x,
        y,
        15.0 * scale,
        &fill([0x4B, 0x35, 0x28, 255]),
    );
    if pinned {
        let tx = 44.0 + text_w + 8.0;
        if let Some(p) = pill(tx, 11.0, tag_w + 12.0, 22.0) {
            pm.fill_path(
                &p,
                &fill([0xFF, 0xB3, 0x7A, 255]),
                FillRule::Winding,
                ts,
                None,
            );
        }
        let (x, y) = at(tx + 6.0, baseline(12.0, 22.0, face));
        face.draw(
            &mut pm,
            tag,
            x,
            y,
            12.0 * scale,
            &fill([0xFF, 0xFF, 0xFF, 255]),
        );
    }
    (image(&pm), ((PAD + 22.0) * scale).round() as i32)
}

/// A 眼神's name in its row.
fn gaze_label(gaze: Gaze) -> &'static str {
    match gaze {
        Gaze::Innocent => tr("無辜"),
        Gaze::Jaded => tr("厭世"),
        Gaze::Sly => tr("奸詐"),
        Gaze::Sleepy => tr("睏睏"),
        Gaze::Dopey => tr("呆萌"),
    }
}

/// Pixels of a 眼神 chip's picture (shown at half that, 52 × 44 in
/// settings.slint, sharp on a screen at 200%).
const GAZE_CHIP: (u32, u32) = (104, 88);

/// Chip pictures drawn on another thread, kept by what they were drawn
/// from: drawn here, the fox's six 眼神 faces took 1.5 s, the window frozen
/// meanwhile (the click before a double-click held it up and her 常駐
/// never took, Roger's report of 2026-12-03).
#[derive(Default)]
struct Chips {
    drawn: HashMap<String, Vec<Image>>,
    job: Option<ChipJob>,
}

/// Chips being drawn. Dropped (another pet picked, the window closed),
/// its thread stops after the picture it is on.
struct ChipJob {
    key: String,
    landed: std::sync::mpsc::Receiver<Vec<Option<tiny_skia::Pixmap>>>,
    /// Held for as long as the pictures are wanted.
    _wanted: Arc<()>,
}

impl Chips {
    /// The pictures for `key`, if drawn.
    fn get(&self, key: &str) -> Option<&[Image]> {
        self.drawn.get(key).map(Vec::as_slice)
    }

    /// Starts drawing the pictures for `key` on another thread, each as
    /// `draw`'s iterator comes to it (made only then: it may cost), unless
    /// they are being drawn. Those being drawn for another key are given
    /// up: page after page looked at, they had all been drawn to the end
    /// side by side.
    fn draw<I>(&mut self, key: String, draw: impl FnOnce() -> I)
    where
        I: Iterator<Item = Option<tiny_skia::Pixmap>> + Send + 'static,
    {
        if self.job.as_ref().is_some_and(|job| job.key == key) {
            return;
        }
        let mut pictures = draw();
        let (tx, landed) = std::sync::mpsc::channel();
        let wanted = Arc::new(());
        let still = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            let mut drawn = Vec::new();
            while still.strong_count() > 0 {
                let Some(picture) = pictures.next() else {
                    let _ = tx.send(drawn);
                    return;
                };
                drawn.push(picture);
            }
        });
        self.job = Some(ChipJob {
            key,
            landed,
            _wanted: wanted,
        });
    }

    /// Takes in the pictures being drawn, if they have landed: the key
    /// they were drawn for.
    fn take(&mut self) -> Option<String> {
        let pictures = self.job.as_ref()?.landed.try_recv().ok()?;
        let key = self.job.take()?.key;
        let pictures = pictures
            .iter()
            .map(|pm| pm.as_ref().map(image).unwrap_or_default())
            .collect();
        self.drawn.insert(key.clone(), pictures);
        Some(key)
    }

    #[cfg(test)]
    fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// Threads to draw chips with, leaving one for the window.
fn chip_threads() -> usize {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    threads.saturating_sub(1).max(1)
}

/// The 眼神 row for pet `p`: 「跟物種一樣」 (its species' own) first, then
/// the five, each a picture of its own face, in its colours, wearing it;
/// shown empty until they are drawn (`take_chips`).
fn show_gazes(ui: &SettingsWindow, st: &mut State, p: &PetSave) {
    let Some(species) = p.species() else {
        return;
    };
    let key = gaze_key(p);
    if let Some(faces) = st.gaze_chips.get(&key) {
        ui.set_gazes(gaze_rows(faces));
    } else {
        ui.set_gazes(gaze_rows(&[]));
        let kinds = &st.kinds;
        st.gaze_chips.draw(key, || {
            let model = colors::painted(p, &kinds.get(species, p.form()).model);
            let coat = model.coat(&p.coat).unwrap_or(0);
            let threads = chip_threads();
            std::iter::once(species_gaze(species))
                .chain(Gaze::ALL)
                .map(move |g| {
                    let chip =
                        chonkgene_render::sprites::face_chip(&model, coat, g, GAZE_CHIP, threads);
                    chip.map(|mut pm| {
                        round_corners(&mut pm, 22.0);
                        pm
                    })
                })
        });
    }
    ui.set_gaze(p.gaze.clone().into());
}

/// Its sleeping hours as its page shows them, and whether they are its
/// own (「恢復預設」 then shown).
fn show_sleep(ui: &SettingsWindow, p: &PetSave) {
    let (from, until) = p.sleep_hours();
    ui.set_sleep_from(clock(from).into());
    ui.set_sleep_until(clock(until).into());
    ui.set_sleep_own(p.sleep.is_some());
}

/// An hour of the day as a clock shows it, `01:00`, `16:30`.
fn clock(h: f32) -> String {
    let m = (h * 60.0).round().rem_euclid(24.0 * 60.0) as u32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Its sleeping hours with `from` (`which` 0) or `until` moved by `steps`
/// half hours, stepping over the other's (a sleep needs some length).
fn step_sleep((from, until): (f32, f32), which: i32, steps: i32) -> (f32, f32) {
    let d = steps as f32 * 0.5;
    let step = |h: f32, other: f32| {
        let h = half_hour(h + d);
        if h == other { half_hour(h + d) } else { h }
    };
    if which == 0 {
        (step(from, until), until)
    } else {
        (from, step(until, from))
    }
}

/// What a pet's chips are drawn in: its species and its colours (its
/// coat, the fox's own colours).
fn colours_key(p: &PetSave) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{:?}",
        p.species, p.coat, p.hair, p.tails, p.seal, p.spell, p.aura, p.custom
    )
}

/// What a pet's 眼神 chips are drawn from: its colours, in its 「造型」.
fn gaze_key(p: &PetSave) -> String {
    format!("{}|{}", colours_key(p), p.form().id())
}

/// The 眼神 row: 「跟物種一樣」 (its species' own) first, then the five;
/// `faces` the pictures in that order, or none yet.
fn gaze_rows(faces: &[Image]) -> ModelRc<GazeRow> {
    let face = |k: usize| faces.get(k).cloned().unwrap_or_default();
    let mut rows = vec![GazeRow {
        id: SharedString::new(),
        label: tr("跟物種一樣").into(),
        face: face(0),
    }];
    rows.extend(Gaze::ALL.into_iter().enumerate().map(|(k, g)| GazeRow {
        id: g.name().into(),
        label: gaze_label(g).into(),
        face: face(k + 1),
    }));
    ModelRc::new(VecModel::from(rows))
}

/// A 「造型」's name in its row.
fn form_label(form: Form) -> &'static str {
    match form {
        Form::Sheet => tr("原畫"),
        Form::Chubby => tr("肉肉"),
        Form::Cute => tr("萌版"),
        Form::Hood => tr("戴帽子"),
        Form::Bare => tr("不頂柚子"),
        Form::Monocle => tr("戴單片眼鏡"),
        Form::Scholar => tr("學者版"),
    }
}

/// What the 「造型」 row says under its chips, for a species with `forms`.
fn forms_hint(forms: &[Form]) -> &'static str {
    if forms.contains(&Form::Cute) {
        tr(
            "肉肉是圓滾滾的大頭版，萌版是照圖還原的毛球版，戴帽子是萌版戴上粉紅兔耳帽；動作、毛色和眼神都一樣。",
        )
    } else if forms.contains(&Form::Bare) {
        tr("肉肉頭上頂著一顆柚子，不頂柚子就是拿掉它；動作、毛色和眼神都一樣。")
    } else if forms.contains(&Form::Scholar) {
        tr(
            "戴單片眼鏡是右眼戴上金框單片眼鏡，學者版再加學士帽和領結；動作、毛色和眼神都一樣，配件的顏色可以自己挑。",
        )
    } else {
        tr("原畫是照原始畫稿的比例，肉肉是圓滾滾的大頭版；動作、毛色和眼神都一樣。")
    }
}

/// How big a 「造型」 chip's pet is drawn (its picture is then cut to the
/// pet, shown at most 80 × 68 in settings.slint; this is about twice
/// that, sharp on a screen at 200%).
const FORM_CHIP_SCALE: f32 = 1.1;

/// The 「造型」 row for pet `p`, for a species with more than one: a chip
/// for each, the pet itself in it, in its colours and 眼神; empty for
/// the rest (the row hides). Pictures shown once drawn, as `show_gazes`.
/// The fox's human looks with them ([`show_human_looks`]).
fn show_forms(ui: &SettingsWindow, st: &mut State, p: &PetSave) {
    let Some(species) = p.species() else {
        return;
    };
    if has_human(species) {
        show_human_looks(ui, st, p);
    }
    let forms = species.forms();
    ui.set_form(p.form().id().into());
    ui.set_forms_hint(forms_hint(forms).into());
    if forms.len() < 2 {
        ui.set_forms(ModelRc::default());
        return;
    }
    let key = form_key(p);
    if let Some(pictures) = st.form_chips.get(&key) {
        ui.set_forms(form_rows(forms, pictures));
        return;
    }
    ui.set_forms(form_rows(forms, &[]));
    let kinds = &st.kinds;
    st.form_chips.draw(key, || {
        let models: Vec<(Arc<Model>, usize)> = forms
            .iter()
            .map(|&f| {
                let model = colors::painted(p, &kinds.get(species, f).model);
                let coat = model.coat(&p.coat).unwrap_or(0);
                (model, coat)
            })
            .collect();
        let gaze = p.gaze();
        let threads = chip_threads();
        models.into_iter().map(move |(model, coat)| {
            let variant = Variant {
                coat,
                chonk: 0.33,
                scale: FORM_CHIP_SCALE,
                gaze,
            };
            let s = render_one(&model, variant, KEYS[0], threads);
            let size = tiny_skia::IntSize::from_wh(s.width, s.height)?;
            trimmed(&tiny_skia::Pixmap::from_vec(s.rgba, size)?, 6)
        })
    });
}

/// What a pet's 「造型」 chips are drawn from: its colours and its 眼神
/// (its body drawn at the usual 0.33: the chips show the build, not how
/// fat it is set, and a slider dragged would draw them over and over).
fn form_key(p: &PetSave) -> String {
    format!("{}|{}", colours_key(p), p.gaze().name())
}

/// The 「造型」 row: a chip for each of `forms`, `pictures` theirs in that
/// order, or none yet.
fn form_rows(forms: &[Form], pictures: &[Image]) -> ModelRc<FormRow> {
    let rows: Vec<FormRow> = forms
        .iter()
        .enumerate()
        .map(|(k, &f)| FormRow {
            id: f.id().into(),
            label: form_label(f).into(),
            picture: pictures.get(k).cloned().unwrap_or_default(),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// A 「人型造型」's name in its row.
fn human_look_label(look: HumanLook) -> &'static str {
    match look {
        HumanLook::Usual => tr("原本"),
        HumanLook::Sheet => tr("原畫"),
        HumanLook::Round => tr("圓滾滾"),
        HumanLook::Hood => tr("狐毛連帽"),
    }
}

/// How big a 「人型造型」 chip's picture is drawn (she stands taller in
/// it than on all fours: see [`FORM_CHIP_SCALE`]).
const LOOK_CHIP_SCALE: f32 = 0.8;

/// The 「人型造型」 row and 髮型 for the fox `p`: a chip for each look,
/// herself in it, in her hairdo and colours; the hairdo she wears in
/// hers (no 髮型 under a hood). Pictures shown once drawn, as
/// `show_gazes`.
fn show_human_looks(ui: &SettingsWindow, st: &mut State, p: &PetSave) {
    let look = p.human_look();
    ui.set_human_look(look.id().into());
    let hairdo = look.hairdo(&p.hairdo);
    ui.set_has_hairdo(hairdo.is_some());
    let at = |h| HAIRDOS.iter().position(|k| Some(*k) == h);
    ui.set_hairdo(at(hairdo).unwrap_or(0) as i32);
    let key = look_key(p);
    if let Some(pictures) = st.look_chips.get(&key) {
        ui.set_human_looks(look_rows(pictures));
        return;
    }
    ui.set_human_looks(look_rows(&[]));
    st.look_chips.draw(key, || {
        let p = p.clone();
        HumanLook::ALL.into_iter().map(move |look| {
            let (model, _) =
                chonkgene_render::skin::human_look(&p.species, look, &p.hairdo, &p.hair).ok()?;
            let model = colors::painted(&p, &Arc::new(model));
            let coat = model.coat(&p.coat).unwrap_or(0);
            let pm = chonkgene_render::portrait(&model, coat, LOOK_CHIP_SCALE, p.gaze())?;
            trimmed(&pm, 6)
        })
    });
}

/// What the 「人型造型」 chips are drawn from: her colours, her 眼神 and
/// her hairdo.
fn look_key(p: &PetSave) -> String {
    format!("{}|{}", form_key(p), p.hairdo)
}

/// The 「人型造型」 row, `pictures` in the order of [`HumanLook::ALL`], or
/// none yet.
fn look_rows(pictures: &[Image]) -> ModelRc<FormRow> {
    let rows: Vec<FormRow> = HumanLook::ALL
        .into_iter()
        .enumerate()
        .map(|(k, look)| FormRow {
            id: look.id().into(),
            label: human_look_label(look).into(),
            picture: pictures.get(k).cloned().unwrap_or_default(),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// `pm` cut to what is drawn on it (alpha past a trace), with `margin`
/// pixels round; none if nothing is.
fn trimmed(pm: &tiny_skia::Pixmap, margin: u32) -> Option<tiny_skia::Pixmap> {
    let (w, h) = (pm.width(), pm.height());
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if pm.pixel(x, y).is_some_and(|px| px.alpha() > 8) {
                (x0, y0) = (x0.min(x), y0.min(y));
                (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x0 >= x1 {
        return None;
    }
    let (x0, y0) = (x0.saturating_sub(margin), y0.saturating_sub(margin));
    let (x1, y1) = ((x1 + margin).min(w), (y1 + margin).min(h));
    let rect = tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, x1 - x0, y1 - y0)?;
    pm.clone_rect(rect)
}

/// Takes in chips drawn on another thread, if they have landed, and shows
/// them if they are still the picked pet's.
fn take_chips(ui: &SettingsWindow, st: &mut State) {
    let pet = st.pet().cloned();
    if let Some(key) = st.gaze_chips.take()
        && pet.as_ref().is_some_and(|p| gaze_key(p) == key)
    {
        ui.set_gazes(gaze_rows(st.gaze_chips.get(&key).unwrap_or_default()));
    }
    if let Some(key) = st.look_chips.take()
        && pet.as_ref().is_some_and(|p| look_key(p) == key)
    {
        ui.set_human_looks(look_rows(st.look_chips.get(&key).unwrap_or_default()));
    }
    if let Some(key) = st.form_chips.take()
        && let Some(p) = pet.filter(|p| form_key(p) == key)
        && let Some(species) = p.species()
    {
        let pictures = st.form_chips.get(&key).unwrap_or_default();
        ui.set_forms(form_rows(species.forms(), pictures));
    }
}

/// Clears the corners of `pm` outside a rounded square of radius `r` (the
/// software renderer clips an image's corners square, see [`rainbow`]).
fn round_corners(pm: &mut tiny_skia::Pixmap, r: f32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            // Distance past the rounded square's edge, pixel centres.
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = px.clamp(r, w as f32 - r);
            let cy = py.clamp(r, h as f32 - r);
            let out = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r;
            let keep = (0.5 - out).clamp(0.0, 1.0);
            if keep < 1.0 {
                let i = (y * w + x) * 4;
                for c in &mut data[i..i + 4] {
                    *c = (f32::from(*c) * keep).round() as u8;
                }
            }
        }
    }
}

fn coat_rows(species: Species, coats: Vec<(String, [u8; 4], [u8; 4])>) -> ModelRc<CoatRow> {
    let rows: Vec<CoatRow> = coats
        .into_iter()
        .map(|(id, main, light)| CoatRow {
            label: coat_label(species, &id).into(),
            id: id.into(),
            main: color(main),
            light: color(light),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// Push the selected pet's fields into the UI and rebuild its preview.
/// Shows the window in the language of the settings: the words in the
/// .slint file (Slint's bundled translations) and the ones made here (the
/// adoption cards' names and blurbs; the rest is made afresh by
/// [`show_pet`]).
/// Each of [`Scene::OWN`], on or off under 「讓牠們自己開場景」.
/// Something with a switch (see [`chonkgene_core::switch`]) as a chip:
/// its group, as the chips' callbacks name it, and its name on the chip.
trait Chipped: Switch {
    const GROUP: &'static str;
    fn label(self) -> &'static str;
    /// Its list of what is off, everyone's or `p`'s.
    fn off(s: &mut Settings) -> &mut Off;
    fn pet_off(p: &mut PetSave) -> &mut Off;
}

impl Chipped for Touch {
    const GROUP: &'static str = "touch";
    fn label(self) -> &'static str {
        match self {
            Touch::Poke => tr("戳戳"),
            Touch::Stroke => tr("摸摸"),
            Touch::Squeeze => tr("捏臉"),
            Touch::Bottom => tr("拍屁股"),
            Touch::PawHug => tr("握手・抱抱"),
            Touch::Lift => tr("抓起來"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.touch_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.touch_off
    }
}

impl Chipped for Together {
    const GROUP: &'static str = "together";
    fn label(self) -> &'static str {
        match self {
            Together::Squabble => tr("吵架"),
            Together::Play => tr("玩打架"),
            Together::Hug => tr("互相抱抱"),
            Together::TalkPast => tr("雞同鴨講"),
            Together::Tipsy => tr("九尾酒瘋"),
            Together::Ride => tr("坐水豚"),
            Together::Huddle => tr("擠成一團"),
            Together::Paws => tr("牽手漂漂"),
            Together::Cling => tr("抱著不放"),
            Together::PushHands => tr("推手"),
            Together::Afraid => tr("怕九尾"),
            Together::Follow => tr("排隊跟著走"),
            Together::Wash => tr("互相理毛"),
            Together::Invite => tr("邀貓玩"),
            Together::Herd => tr("帶小的回來"),
            Together::Heap => tr("挨著睡"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.together_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.together_off
    }
}

impl Chipped for Spell {
    const GROUP: &'static str = "spell";
    fn label(self) -> &'static str {
        match self {
            Spell::Freeze => tr("定身術"),
            Spell::Bless => tr("祝福術"),
            Spell::Call => tr("招喚術"),
            Spell::Zap => tr("天雷"),
            Spell::Gravity => tr("重力術"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.spells_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.spells_off
    }
}

impl Chipped for Notice {
    const GROUP: &'static str = "notice";
    fn label(self) -> &'static str {
        match self {
            Notice::Welcome => tr("歡迎你回來"),
            Notice::Snack => tr("聽到點心"),
            Notice::Lazy => tr("叫牠會喊累"),
            Notice::Autumn => tr("秋天特別餓"),
            Notice::Call => tr("聽到叫聲"),
            Notice::Alarm => tr("跺腳示警"),
            Notice::Bang => tr("聽到巨響"),
            Notice::Dusk => tr("黃昏會叫"),
            Notice::Balk => tr("叫牠會拒走"),
            Notice::Squabble => tr("看到會勸架"),
            Notice::Alone => tr("落單會叫"),
            Notice::Bonk => tr("用頭蹭游標"),
            Notice::Stare => tr("引別隻一起看"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.notice_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.notice_off
    }
}

impl Chipped for Reach {
    const GROUP: &'static str = "reach";
    fn label(self) -> &'static str {
        match self {
            Reach::Spells => tr("會被法術影響"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.reach_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.reach_off
    }
}

impl Chipped for Pastime {
    const GROUP: &'static str = "pastime";
    fn label(self) -> &'static str {
        match self {
            Pastime::Read => tr("貓頭鷹看書"),
            Pastime::Charm => tr("九尾狐畫符"),
            Pastime::Tea => tr("九尾狐泡茶"),
            Pastime::Telly => tr("折耳貓看電視"),
            Pastime::Laptop => tr("曼赤肯打電腦"),
            Pastime::Limber => tr("小貓熊做早操"),
            Pastime::Zen => tr("水豚打坐"),
            Pastime::Commute => tr("企鵝去上班"),
            Pastime::TaiChi => tr("熊貓打太極"),
            Pastime::Coffee => tr("無尾熊喝咖啡"),
            Pastime::Dine => tr("天竺鼠吃沙拉"),
            Pastime::Phone => tr("海獺滑手機"),
            Pastime::Shades => tr("沙漠貓戴墨鏡"),
            Pastime::School => tr("小雞去上學"),
            Pastime::Paper => tr("柴犬看報紙"),
            Pastime::Dip => tr("小鴨游泳"),
            Pastime::Knit => tr("山雀織毛線"),
            Pastime::Lift => tr("黑熊舉槓鈴"),
            Pastime::Garden => tr("兔子種蘿蔔"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.pastimes_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.pastimes_off
    }
}

impl Chipped for Scene {
    const GROUP: &'static str = "scene";
    fn label(self) -> &'static str {
        match self {
            Scene::Onsen => tr("泡溫泉"),
            Scene::Pond => tr("玩水池"),
            Scene::Sunbeam => tr("曬太陽"),
            Scene::Perch => tr("上樹枝"),
            Scene::Butterfly => tr("追蝴蝶"),
            Scene::Seeds => tr("啄種子"),
            Scene::Bone => tr("啃骨頭"),
            Scene::Foxfire => tr("狐火"),
            Scene::Dance => tr("跳舞"),
            Scene::Den => tr("挖沙洞"),
            Scene::Dangle => tr("倒掛"),
            Scene::Trunk => tr("爬視窗"),
            Scene::Bamboo => tr("啃竹子"),
        }
    }
    fn off(s: &mut Settings) -> &mut Off {
        &mut s.scenes_off
    }
    fn pet_off(p: &mut PetSave) -> &mut Off {
        &mut p.scenes_off
    }
}

/// Chips for `items`: on as `off` says; `locked`, those off for
/// everyone (on a pet's page: greyed, the pet's own switch kept).
fn chips<T: Chipped>(items: &[T], off: &Off, everyone: Option<&Off>) -> ModelRc<Chip> {
    ModelRc::new(VecModel::from(chip_rows(items, off, everyone)))
}

fn chip_rows<T: Chipped>(items: &[T], off: &Off, everyone: Option<&Off>) -> Vec<Chip> {
    items
        .iter()
        .map(|&t| Chip {
            id: t.id().into(),
            label: t.label().into(),
            on: off.is_on(t),
            locked: everyone.is_some_and(|e| !e.is_on(t)),
        })
        .collect()
}

/// The chips of the fox's own spells (`spells`, everyone's or hers), as
/// [`chips`], and her 狐火 among them, second as on her menu (Roger's
/// forty-second pass, item 2: kept in the same list by its scene's id).
fn spell_chips(spells: &[Spell], off: &Off, everyone: Option<&Off>) -> ModelRc<Chip> {
    let mut rows = chip_rows(spells, off, everyone);
    if !spells.is_empty() {
        let fire = chip_rows(&[Scene::Foxfire], off, everyone);
        rows.splice(1.min(rows.len())..1.min(rows.len()), fire);
    }
    ModelRc::new(VecModel::from(rows))
}

/// What a pet of `species` may get up to with another: 雞同鴨講 only the
/// chick and the duckling, 坐水豚 only the capybara and those that climb,
/// 推手 all but the fox (it does nothing to her), 怕九尾 only the giant
/// panda and her, 互相理毛 all but the birds, 邀貓玩 the Shiba and the
/// cats, 帶小的回來 the fox and the little ones.
fn pet_together(species: Species) -> Vec<Together> {
    let talks = matches!(species, Species::Chick | Species::Duck);
    (Together::ALL.iter().copied())
        .filter(|&t| match t {
            Together::TalkPast => talks,
            Together::Ride => species.carries() || species.rides(),
            Together::PushHands => species != Species::Fox,
            Together::Afraid => species.repels() || species == Species::Fox,
            Together::Follow => species.follows() || species.leads(),
            Together::Wash => species.has_fur(),
            Together::Invite => species == Species::Shiba || species.snubs(),
            Together::Herd => species.herds() || species.follows(),
            _ => true,
        })
        .collect()
}

/// What a pet of `species` notices by itself: you, back again, and each
/// its own besides.
fn pet_notices(species: Species) -> &'static [Notice] {
    match species {
        Species::GuineaPig => &[Notice::Welcome, Notice::Snack, Notice::Bang],
        Species::Panda => &[Notice::Welcome, Notice::Lazy],
        Species::BlackBear => &[Notice::Welcome, Notice::Autumn],
        Species::Shiba => &[Notice::Welcome, Notice::Call, Notice::Balk],
        Species::Rabbit => &[Notice::Welcome, Notice::Alarm],
        Species::Chick | Species::Duck | Species::Penguin => &[Notice::Welcome, Notice::Alone],
        Species::Munchkin | Species::Fold | Species::SandCat => {
            &[Notice::Welcome, Notice::Bonk, Notice::Stare]
        }
        Species::Owl => &[
            Notice::Welcome,
            Notice::Bang,
            Notice::Dusk,
            Notice::Squabble,
        ],
        _ => &[Notice::Welcome],
    }
}

/// The spells a pet of `species` casts by herself: the fox's.
fn pet_spells(species: Species) -> &'static [Spell] {
    if species == Species::Fox {
        Spell::ALL
    } else {
        &[]
    }
}

/// Everyone's switches (互動與聲音), and the pet's page's if one is
/// open.
fn show_switches(ui: &SettingsWindow, st: &State) {
    let s = &st.settings;
    ui.set_touch_chips(chips(Touch::ALL, &s.touch_off, None));
    ui.set_together_chips(chips(Together::ALL, &s.together_off, None));
    ui.set_notice_chips(chips(Notice::ALL, &s.notice_off, None));
    ui.set_spell_chips(spell_chips(Spell::ALL, &s.spells_off, None));
    ui.set_scene_chips(chips(Scene::ALL, &s.scenes_off, None));
    ui.set_pastime_chips(chips(&Pastime::ALL, &s.pastimes_off, None));
    ui.set_spells_reach(s.reach_off.is_on(Reach::Spells));
    ui.set_spell_time(spell_time_index(s.spell_time()));
    if let Some(p) = st.pet() {
        show_pet_switches(ui, s, p);
    }
}

/// Pet `p`'s own switches, on its page: those off for everyone greyed.
fn show_pet_switches(ui: &SettingsWindow, s: &Settings, p: &PetSave) {
    let Some(species) = p.species() else {
        return;
    };
    // All of a group locked with its master switch off: the scenes with
    // 「讓牠們自己開場景」, what they do together and the spells with
    // 非理性模式.
    fn all_off<T: Switch>() -> Off {
        Off(T::ALL.iter().map(|t| t.id().to_string()).collect())
    }
    let (scenes, together, spells) = (
        if s.own_scenes {
            s.scenes_off.clone()
        } else {
            all_off::<Scene>()
        },
        if s.irrational {
            s.together_off.clone()
        } else {
            all_off::<Together>()
        },
        if s.irrational {
            s.spells_off.clone()
        } else {
            let mut off = all_off::<Spell>();
            off.set(Scene::Foxfire, false);
            off
        },
    );
    ui.set_pet_touch_chips(chips(Touch::ALL, &p.touch_off, Some(&s.touch_off)));
    // Her 狐火 is among her spells.
    let own: Vec<Scene> = (species.scenes().iter().copied())
        .filter(|s| Scene::OWN.contains(s))
        .collect();
    ui.set_pet_scene_chips(chips(&own, &p.scenes_off, Some(&scenes)));
    ui.set_pet_notice_chips(chips(
        pet_notices(species),
        &p.notice_off,
        Some(&s.notice_off),
    ));
    let mine = pet_together(species);
    ui.set_pet_together_chips(chips(&mine, &p.together_off, Some(&together)));
    ui.set_pet_spell_chips(spell_chips(
        pet_spells(species),
        &p.spells_off,
        Some(&spells),
    ));
    ui.set_pet_reach_chips(chips(Reach::ALL, &p.reach_off, Some(&s.reach_off)));
    ui.set_pet_pastime_chips(chips(
        species.pastimes(),
        &p.pastimes_off,
        Some(&s.pastimes_off),
    ));
    // 0 「跟大家一樣」, then 短・普通・長.
    ui.set_pet_spell_time(p.spell_time().map_or(0, |t| spell_time_index(t) + 1));
}

/// 「法術時間」's choice for `t` (短・普通・長), and back.
fn spell_time_index(t: SpellTime) -> i32 {
    SpellTime::ALL.iter().position(|&k| k == t).unwrap_or(1) as i32
}

fn spell_time_at(i: i32) -> Option<SpellTime> {
    SpellTime::ALL.get(usize::try_from(i).ok()?).copied()
}

/// Turns over switch `id` (one of `T`'s) in `off`: true if there is one.
fn flip<T: Chipped>(off: &mut Off, id: &str) -> bool {
    let Some(t) = T::from_id(id) else {
        return false;
    };
    let on = off.is_on(t);
    off.set(t, !on);
    true
}

/// Turns over a switch among the fox's spells in `off`: one of
/// [`Spell`]'s or her 狐火 (see [`spell_chips`]).
fn flip_spell(off: &mut Off, id: &str) -> bool {
    if id == Scene::Foxfire.id() {
        let on = off.is_on(Scene::Foxfire);
        off.set(Scene::Foxfire, !on);
        return true;
    }
    flip::<Spell>(off, id)
}

/// Turns over everyone's switch `id` of `group` (a chip's): true if
/// there is one.
fn flip_everyone(s: &mut Settings, group: &str, id: &str) -> bool {
    if group == Touch::GROUP {
        flip::<Touch>(Touch::off(s), id)
    } else if group == Together::GROUP {
        flip::<Together>(Together::off(s), id)
    } else if group == Notice::GROUP {
        flip::<Notice>(Notice::off(s), id)
    } else if group == Spell::GROUP {
        flip_spell(Spell::off(s), id)
    } else if group == Scene::GROUP {
        flip::<Scene>(Scene::off(s), id)
    } else if group == Reach::GROUP {
        flip::<Reach>(Reach::off(s), id)
    } else if group == Pastime::GROUP {
        flip::<Pastime>(Pastime::off(s), id)
    } else {
        false
    }
}

/// Turns over pet `p`'s own switch `id` of `group`: true if there is one.
fn flip_pet(p: &mut PetSave, group: &str, id: &str) -> bool {
    if group == Touch::GROUP {
        flip::<Touch>(Touch::pet_off(p), id)
    } else if group == Together::GROUP {
        flip::<Together>(Together::pet_off(p), id)
    } else if group == Notice::GROUP {
        flip::<Notice>(Notice::pet_off(p), id)
    } else if group == Spell::GROUP {
        flip_spell(Spell::pet_off(p), id)
    } else if group == Scene::GROUP {
        flip::<Scene>(Scene::pet_off(p), id)
    } else if group == Reach::GROUP {
        flip::<Reach>(Reach::pet_off(p), id)
    } else if group == Pastime::GROUP {
        flip::<Pastime>(Pastime::pet_off(p), id)
    } else {
        false
    }
}

fn use_language(ui: &SettingsWindow, st: &mut State) {
    use slint::Model as _;
    let lang = st.settings.lang();
    st.settings.speak();
    // Names and 「牠怎麼叫你」 nobody changed follow the language (the pet
    // process does the same to its own copy and its save).
    st.pets.localize_defaults();
    let id = if lang == Lang::ZhTw { "" } else { lang.id() };
    if let Err(e) = slint::select_bundled_translation(id) {
        eprintln!("no {} words for the settings window: {e}", lang.id());
    }
    let rows = ui.get_species();
    for (i, s) in Species::ALL.into_iter().enumerate() {
        if let Some(mut row) = rows.row_data(i) {
            row.label = s.label().into();
            row.blurb = blurb(s).into();
            rows.set_row_data(i, row);
        }
    }
    show_switches(ui, st);
}

fn show_pet(ui: &SettingsWindow, st: &mut State) {
    show_rows(ui, st);
    let Some(p) = st.pet().cloned() else {
        ui.set_selected_pet(SharedString::new());
        ui.set_playroom(false);
        st.preview = None;
        return;
    };
    let Some(species) = p.species() else {
        return;
    };
    ui.set_selected_pet(p.id.to_string().into());
    ui.set_species_label(species.label().into());
    ui.set_pet_name(p.name.clone().into());
    ui.set_pet_you(shown_you(&p, &st.settings.you).into());
    ui.set_coats(coat_rows(species, st.coats(species, p.form())));
    ui.set_coat(p.coat.clone().into());
    show_gazes(ui, st, &p);
    show_forms(ui, st, &p);
    show_pet_switches(ui, &st.settings, &p);
    ui.set_sounds(sound_rows(species));
    ui.set_tries(try_groups(species));
    ui.set_trying(SharedString::new());
    let human = has_human(species);
    ui.set_has_human(human);
    if human {
        ui.set_form_lock(match p.form_lock {
            FormLock::Free => 0,
            FormLock::Beast => 1,
            FormLock::Human => 2,
        });
    }
    show_paint(ui, st);
    ui.set_chonk(p.chonk);
    ui.set_size(p.size);
    ui.set_ticklish(p.ticklish);
    ui.set_patience(p.patience);
    ui.set_energy(p.energy);
    show_sleep(ui, &p);
    ui.set_preview_tint(tint(species));
    ui.set_preview_line(body_line(species, p.chonk).into());
    let progress = p.xp * 100 / XP_PER_LEVEL;
    ui.set_level_text(
        trf(
            "親密度 Lv.{level}（{progress}%）",
            &[
                ("level", &p.level.to_string()),
                ("progress", &progress.to_string()),
            ],
        )
        .into(),
    );
    ui.set_confirm_release(false);
    make_preview(st, &p);
}

/// The skinned model `p` is drawn with here, in its colours: the fox's
/// human form in her hairdo and hair colour if she is in it (and true),
/// else its four-legged one; none for a pet without either.
fn pet_mesh(st: &State, p: &PetSave) -> Option<(Arc<Model>, bool)> {
    let species = p.species()?;
    let human = (p.human && has_human(species))
        .then(|| {
            chonkgene_render::skin::human_look(species.id(), p.human_look(), &p.hairdo, &p.hair)
                .ok()
        })
        .flatten()
        .map(|(m, _)| (Arc::new(m), true));
    let quad = || st.kinds.get(species, p.form()).quad.clone();
    let (mesh, human) = human.or_else(|| Some((quad()?, false)))?;
    Some((colors::painted(p, &mesh), human))
}

/// The pet's preview, made afresh: as it is now (the fox in her human
/// form, in her hairdo and hair colour, if she is in it).
fn make_preview(st: &mut State, p: &PetSave) {
    let Some(species) = p.species() else {
        return;
    };
    // The same pet made again (another 「造型」): as zoomed in as it was,
    // as large (in 「試試看」 or not).
    let (view, scale, enlarge) = st
        .preview
        .as_ref()
        .filter(|pv| pv.pet == p.id)
        .map_or((View::FIT, 1.0, 1.0), |pv| (pv.view, pv.scale, pv.enlarge));
    // Its 摸摸 too, with its hands taken away (a new animator).
    let petting = (st.preview.as_mut())
        .filter(|pv| pv.pet == p.id)
        .and_then(|pv| pv.petting.take());
    if let Some(renderer) = preview_renderer(st, p, scale) {
        // Pops hide cuts between sprites; GPU frames blend instead.
        let pops = !renderer.is_gpu();
        // 「固定視角」 holds for every pet, at the angle it was turned to.
        let mut turn = st
            .preview
            .as_ref()
            .map(|pv| pv.turn)
            .filter(|t| st.view_fixed && t.fixed())
            .unwrap_or_default();
        turn.fix(st.view_fixed);
        let mut anim = Animator::new(p.id, p.chonk, species.waddle())
            .with_habits(species.habits())
            .with_slow_blinks(species.slow_blinks())
            .with_pops(pops);
        let petting = petting.map(|mut petting| {
            petting.stop(&mut anim);
            petting
        });
        st.preview = Some(Preview {
            pet: p.id,
            form: p.form(),
            turn,
            grab: None,
            acting: None,
            trying: None,
            petting,
            page_line: None,
            canvas: None,
            drawn: Instant::now(),
            renderer,
            anim,
            view,
            enlarge,
            scale,
            rescale_at: None,
            next: None,
        });
    }
}

/// A renderer for `p`'s preview drawing at `scale` (1.0 = 100%): as it is
/// now (the fox in her human form, in her hairdo and hair colour, if she
/// is in it), shown whole.
fn preview_renderer(st: &State, p: &PetSave, scale: f32) -> Option<Renderer> {
    let species = p.species()?;
    let kind = st.kinds.get(species, p.form());
    let model = colors::painted(p, &kind.model);
    let mesh = pet_mesh(st, p).map(|(m, _)| m);
    let coat = mesh.as_deref().unwrap_or(&model).coat(&p.coat).unwrap_or(0);
    let mut renderer = Renderer::new(model, mesh, scale, p.chonk, coat)?;
    renderer.set_gaze(p.gaze());
    // The only pet in this window: each frame shows in the tick that asks
    // for it.
    renderer.set_eager(true);
    // Shown whole: turned round, nothing cut off along the bottom.
    renderer.set_framed(true);
    Some(renderer)
}

/// The preview zoomed to `view` (縮放檢視): shown so, and its renderer made
/// again at the scale that wants a moment later (`window`: the window's
/// scale factor).
fn set_view(pv: &mut Preview, view: View, window: f32) {
    pv.view = view;
    let want = render_scale(view.zoom * pv.enlarge, window, pv.renderer.is_gpu());
    let going = pv.next.as_ref().map_or(pv.scale, |(_, s)| *s);
    pv.rescale_at = (want != going).then(|| Instant::now() + RESCALE_AFTER);
}

/// The renderer is made again at the zoom's scale this long after the last
/// change (a wheel turned on: not one for every notch).
const RESCALE_AFTER: Duration = Duration::from_millis(250);

/// Logical pixels the mouse may move sideways, pressed on the pet, and still
/// poke it; further, it turns it round instead.
const POKE_SLOP: f32 = 6.0;

/// Where `at` on the preview (`size`, logical pixels) is on the pet's
/// picture (`pic` pixels, drawn fitted inside it and centred), if on it.
fn picture_point(pic: (u32, u32), at: (f32, f32), size: (f32, f32)) -> Option<(f32, f32)> {
    let (w, h) = (pic.0 as f32, pic.1 as f32);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let k = (size.0 / w).min(size.1 / h);
    let x = (at.0 - 0.5 * (size.0 - w * k)) / k;
    let y = (at.1 - 0.5 * (size.1 - h * k)) / k;
    ((0.0..w).contains(&x) && (0.0..h).contains(&y)).then_some((x, y))
}

/// The mouse down on the preview at `at` (its size `size`, logical pixels;
/// Roger's thirty-seventh pass: 「旋轉時……且可戳它」): on the pet, turned
/// whichever way, it squishes in under the finger as on the desktop, to be
/// poked there when let go (in 「試試看」, touched as on the desktop: see
/// [`Petting`]); beside it, the turn takes hold.
fn preview_down(pv: &mut Preview, at: (f32, f32), size: (f32, f32)) {
    // Whatever it was trying out is over (asleep, it wakes).
    if pv.trying.take().is_some() {
        tryout::reset(&mut pv.anim, &mut pv.renderer);
    }
    let spot = picture_point(pv.renderer.size(), pv.view.unzoom(at), size);
    let zone = spot.and_then(|(x, y)| Zone::from_name(pv.renderer.hit(x, y)?));
    match (zone, spot, &mut pv.petting) {
        (Some(zone), Some(spot), Some(petting)) => petting.down(&mut pv.anim, zone, spot),
        (Some(zone), Some(spot), None) => pv.anim.press(zone, spot),
        _ => pv.turn.hold(true),
    }
    pv.grab = Some(Grab {
        poke: zone,
        pan: false,
        from: at,
        last_x: at.0,
        last_y: at.1,
        size,
    });
}

/// The right button down on the preview at `at`: the zoomed picture moved
/// about as it drags (縮放檢視).
fn preview_pan_down(pv: &mut Preview, at: (f32, f32), size: (f32, f32)) {
    pv.grab = Some(Grab {
        poke: None,
        pan: true,
        from: at,
        last_x: at.0,
        last_y: at.1,
        size,
    });
}

/// The mouse moved to `at`, down on the preview: kneading the pet under it,
/// or, dragged sideways (past [`POKE_SLOP`] from where it came down on the
/// pet), turning it round; zoomed in, dragged up or down, moving the
/// picture up or down too (the right button: any way, never turning). In
/// 「試試看」 a hand on the pet rubs it, never turns it (the turn is beside
/// it).
fn preview_moved(pv: &mut Preview, at: (f32, f32)) {
    let Some(grab) = &mut pv.grab else {
        return;
    };
    let zoomed = pv.view.zoom > 1.0;
    let d = (at.0 - grab.last_x, at.1 - grab.last_y);
    let (from, size) = (grab.from, grab.size);
    match grab.poke {
        _ if grab.pan => pv.view = pv.view.panned(d, size),
        Some(_)
            if pv.petting.is_none()
                && ((at.0 - from.0).abs() > POKE_SLOP
                    || (zoomed && (at.1 - from.1).abs() > POKE_SLOP)) =>
        {
            pv.anim.let_go();
            pv.turn.hold(true);
            pv.turn.drag(at.0 - from.0);
            if zoomed {
                pv.view = pv.view.panned((0.0, at.1 - from.1), size);
            }
            grab.poke = None;
        }
        Some(_) => {
            let unzoomed = pv.view.unzoom(at);
            match (
                picture_point(pv.renderer.size(), unzoomed, size),
                &mut pv.petting,
            ) {
                (Some(spot), Some(petting)) => petting.moved(&mut pv.anim, spot),
                (Some(spot), None) => pv.anim.knead(spot),
                (None, _) => {}
            }
        }
        None => {
            pv.turn.drag(d.0);
            if zoomed {
                pv.view = pv.view.panned((0.0, d.1), size);
            }
        }
    }
    grab.last_x = at.0;
    grab.last_y = at.1;
}

/// The mouse let go of the preview: the pet poked where it was pressed (in
/// 「試試看」, what that was: see [`Petting::up`]), or the turn let go
/// (easing back, or with 「固定視角」 staying).
fn preview_up(pv: &mut Preview) {
    match pv.grab.take().map(|g| (g.poke, g.pan)) {
        Some((_, true)) => {}
        Some((Some(_), _)) if pv.petting.is_some() => {
            if let Some(petting) = &mut pv.petting {
                petting.up(&mut pv.anim);
            }
        }
        Some((Some(zone), _)) => pv.anim.poke(zone),
        Some((None, _)) => pv.turn.hold(false),
        None => {}
    }
}

/// How long the preview keeps the face of a sound from the 聲音 row.
const ACTING: Duration = Duration::from_millis(1600);

/// The preview acts out `sound`: its call, a look at you; a laugh, the
/// giggles; cross, a pout; content, a happy squint.
fn act_out(pv: &mut Preview, sound: Sound) {
    let face = match sound {
        Sound::Laugh => Expression::Giggle,
        Sound::Grumpy => Expression::Sulk,
        Sound::Purr | Sound::Greet => Expression::Happy,
        _ => {
            pv.anim.noticed();
            return;
        }
    };
    pv.anim.expression = face;
    pv.acting = Some(Instant::now() + ACTING);
}

/// The 聲音 row for species `species` (see [`sounds::showcase`]).
fn sound_rows(species: Species) -> ModelRc<SoundRow> {
    let rows: Vec<SoundRow> = sounds::showcase(species)
        .into_iter()
        .map(|(sound, label)| SoundRow {
            id: format!("{sound:?}").into(),
            label: tr(label).into(),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn tick_preview(ui: &SettingsWindow, st: &mut State) {
    // Zoomed in or out a moment ago: a renderer at the scale that wants,
    // drawn till it can be seen.
    let window = ui.window().scale_factor();
    if let Some(pv) = &st.preview
        && pv.rescale_at.is_some_and(|at| Instant::now() >= at)
    {
        let id = pv.pet;
        let want = render_scale(pv.view.zoom * pv.enlarge, window, pv.renderer.is_gpu());
        let next = (st.pets.pets.iter().find(|p| p.id == id).cloned())
            .filter(|_| want != pv.scale)
            .and_then(|p| preview_renderer(st, &p, want))
            .map(|r| (r, want));
        if let Some(pv) = &mut st.preview {
            pv.rescale_at = None;
            pv.next = next;
        }
    }
    let Some(pv) = &mut st.preview else {
        return;
    };
    show_view(ui, pv.view);
    // Turning, as smooth as it goes.
    let fps = if pv.turn.moving() {
        60
    } else {
        pv.renderer.min_fps().clamp(PREVIEW_FPS, 60)
    };
    let now = Instant::now();
    let since = now.saturating_duration_since(pv.drawn);
    // A little early is fine: the timer's ticks are not exact.
    if since.as_secs_f32() < 0.9 / fps as f32 {
        return;
    }
    pv.drawn = now;
    if pv.acting.is_some_and(|until| now >= until) {
        pv.acting = None;
        pv.anim.expression = Expression::Neutral;
    }
    let dt = since.as_secs_f32().min(0.25);
    // Touched in 「試試看」: its mind and your hands (found on its last
    // picture); its words in the preview's bubble, its sounds (heard with
    // the sound off on the desktop, as the 聲音 tab's: asked for here).
    let s = tryout::scale(&pv.renderer);
    if let Some(petting) = &mut pv.petting {
        petting.step(dt, &mut pv.anim, &mut pv.renderer, s);
        let (id, species, pitch) = petting.voice();
        let volume = f32::from(st.settings.volume) / 100.0;
        for (sound, louder) in petting.take_sounds() {
            st.sounds.get_or_insert_with(Sounds::new).play_now(
                id,
                species,
                sound,
                (volume * louder).min(1.0),
                pitch,
            );
        }
        match petting.line() {
            Some(line) => {
                if pv.page_line.is_none() {
                    pv.page_line = Some(ui.get_preview_line());
                }
                if ui.get_preview_line() != line {
                    ui.set_preview_line(line.into());
                }
            }
            None => {
                if let Some(line) = pv.page_line.take() {
                    ui.set_preview_line(line);
                }
            }
        }
        if petting.playing().is_none() && ui.get_trying().starts_with("hand-") {
            ui.set_trying(SharedString::new());
        }
    }
    // Held up by 定身術 it is frozen mid-pose.
    if !pv.trying.as_ref().is_some_and(tryout::Playing::frozen) {
        pv.anim.step(dt);
    }
    if let Some(p) = &mut pv.trying
        && !p.step(dt, &mut pv.anim)
    {
        pv.trying = None;
        tryout::reset(&mut pv.anim, &mut pv.renderer);
        ui.set_trying(SharedString::new());
    }
    // A sound part way through (its cough, singed), in its voice.
    if let Some(sound) = pv.trying.as_mut().and_then(tryout::Playing::take_sound)
        && let Some(pet) = st.pets.pets.iter().find(|p| p.id == pv.pet)
        && let Some(species) = pet.species()
    {
        let volume = f32::from(st.settings.volume) / 100.0;
        let pitch = chonkgene_core::sound::voice_pitch(pet.size, pet.chonk);
        st.sounds
            .get_or_insert_with(Sounds::new)
            .play_now(pet.id, species, sound, volume, pitch);
    }
    let mut params = pv.anim.params();
    if let Some(p) = &pv.trying {
        p.looks(&mut params);
    }
    params.turn = pv.turn.step(dt);
    let asleep = (pv.trying.as_ref().and_then(tryout::Playing::asleep))
        .or_else(|| pv.petting.as_ref().and_then(Petting::asleep));
    pv.renderer.poll();
    if let Some((next, scale)) = &mut pv.next {
        next.poll();
        if let Some(p) = &pv.trying {
            p.ready(next);
        }
        match asleep {
            Some(phase) => next.render_asleep(&params, phase),
            None => next.render(&params, pv.anim.expression),
        };
        if next.ready() {
            pv.scale = *scale;
            if let Some((next, _)) = pv.next.take() {
                pv.renderer = next;
            }
        }
    }
    match asleep {
        Some(phase) => pv.renderer.render_asleep(&params, phase),
        None => pv.renderer.render(&params, pv.anim.expression),
    };
    let base = pv.renderer.pixmap();
    let petting = pv.petting.as_ref().filter(|p| p.drawing());
    if pv.trying.is_none() && petting.is_none() {
        ui.set_preview(image(base));
        return;
    }
    // With what it is trying out, or your hands and its hearts, drawn over
    // it.
    let fits = (pv.canvas.as_ref())
        .is_some_and(|c| c.width() == base.width() && c.height() == base.height());
    if !fits {
        pv.canvas = tiny_skia::Pixmap::new(base.width(), base.height());
    }
    if let Some(canvas) = pv.canvas.as_mut() {
        match (&pv.trying, petting) {
            (Some(p), _) => p.compose(base, &pv.renderer, pv.anim.facing, canvas),
            (None, Some(p)) => p.compose(base, &pv.renderer, pv.anim.facing, s, canvas),
            (None, None) => {}
        }
        ui.set_preview(image(canvas));
    }
}

/// 「試試看」 for `species`: its groups, each under its caption.
fn try_groups(species: Species) -> ModelRc<TryGroup> {
    let mut groups: Vec<(tryout::Group, Vec<TryRow>)> = Vec::new();
    for (group, t) in tryout::list(species) {
        let row = TryRow {
            id: tryout::id(t).into(),
            label: tryout::label(t).into(),
        };
        match groups.last_mut() {
            Some((g, rows)) if *g == group => rows.push(row),
            _ => groups.push((group, vec![row])),
        }
    }
    let rows: Vec<TryGroup> = groups
        .into_iter()
        .map(|(g, rows)| TryGroup {
            caption: g.caption().into(),
            how: SharedString::new(),
            rows: ModelRc::new(VecModel::from(rows)),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// 「試試看」's 摸摸 for `species` (`human`: the fox in her human form):
/// its groups, each under its caption and how it is done with the mouse
/// (`taps` taps to an action).
fn hand_groups(species: Species, human: bool, taps: u8) -> ModelRc<TryGroup> {
    let mut groups: Vec<(petting::Group, Vec<TryRow>)> = Vec::new();
    for (group, hand) in petting::list(species, human) {
        let row = TryRow {
            id: petting::id(hand).into(),
            label: petting::label(hand).into(),
        };
        match groups.last_mut() {
            Some((g, rows)) if *g == group => rows.push(row),
            _ => groups.push((group, vec![row])),
        }
    }
    let rows: Vec<TryGroup> = groups
        .into_iter()
        .map(|(g, rows)| TryGroup {
            caption: g.caption().into(),
            how: g.how(taps).into(),
            rows: ModelRc::new(VecModel::from(rows)),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// The preview's zoom as the window shows it (縮放檢視).
fn show_view(ui: &SettingsWindow, view: View) {
    if ui.get_preview_zoom() != view.zoom {
        ui.set_preview_zoom(view.zoom);
    }
    let (x, y) = (ui.get_preview_x(), ui.get_preview_y());
    if (x, y) != view.at {
        ui.set_preview_x(view.at.0);
        ui.set_preview_y(view.at.1);
    }
}

/// The size every pet has, percent, for 大家的大小; 0 when they differ.
fn common_size(pets: &Pets) -> i32 {
    let mut sizes = pets.pets.iter().map(|p| (p.size * 100.0).round() as i32);
    let first = sizes.next().unwrap_or(0);
    if sizes.all(|s| s == first) { first } else { 0 }
}

/// What a pet's 「牠怎麼叫你」 box shows: its own, or nothing (the shared
/// one greyed behind it) while it follows 「大家怎麼叫你」.
fn shown_you(p: &PetSave, everyone: &str) -> String {
    if !everyone.is_empty() && p.you_untouched() {
        String::new()
    } else {
        p.you.clone()
    }
}

/// Store what was typed as the picked pet's name (`you`: 「牠怎麼叫你」):
/// trimmed, at most so many characters; empty, or the same, it stays as it
/// was. With 「大家怎麼叫你」 set, a 「牠怎麼叫你」 left empty or typed as
/// the shared one follows that. Gives back what it is now, for the field
/// to show.
fn commit_text(ui: &SettingsWindow, st: &mut State, you: bool, typed: &str) -> SharedString {
    let most = if you { MAX_YOU } else { MAX_NAME };
    let clean: String = typed.trim().chars().take(most).collect::<String>();
    let clean = clean.trim().to_string();
    let everyone = st.settings.you.clone();
    let Some((now, follows)) = st.pet().map(|p| {
        if you {
            (shown_you(p, &everyone), p.you_untouched())
        } else {
            (p.name.clone(), false)
        }
    }) else {
        return typed.into();
    };
    if you && !everyone.is_empty() && (clean.is_empty() || clean == everyone) {
        if !follows {
            edit(ui, st, PetSave::follow_everyone);
        }
        return SharedString::new();
    }
    if clean.is_empty() || clean == now {
        return now.into();
    }
    edit(ui, st, |p| {
        if you {
            p.set_own_you(clean.clone(), &everyone);
        } else {
            p.name = clean.clone();
        }
    });
    clean.into()
}

/// Store what was typed as 「大家怎麼叫你」 (empty: each its own) and send
/// it; the picked pet's box shows what it follows now. Gives back what it
/// is, for the box to show.
fn commit_everyone(ui: &SettingsWindow, st: &mut State, typed: &str) -> SharedString {
    let clean = store::clean_you(typed);
    if clean != st.settings.you {
        st.settings.you = clean.clone();
        st.send_settings();
        if let Some(p) = st.pet() {
            ui.set_pet_you(shown_you(p, &clean).into());
        }
    }
    clean.into()
}

/// The cards picked on the adoption page, in the order picked: each
/// species and its coat.
type Picks = Vec<(Species, String)>;

/// A click on species `s`'s card: picked, in its first coat `first`, or, if
/// it was, put back. True if it is picked now.
fn toggle_pick(picks: &mut Picks, s: Species, first: &str) -> bool {
    if let Some(i) = picks.iter().position(|p| p.0 == s) {
        picks.remove(i);
        false
    } else {
        picks.push((s, first.into()));
        true
    }
}

/// 「全部都要」: every species in `all` picked (after those picked, in the
/// list's order, each in its first coat), or, all picked already, none.
fn pick_all(picks: &mut Picks, all: &[Species], first: impl Fn(Species) -> String) {
    if all.iter().all(|s| picks.iter().any(|p| p.0 == *s)) {
        picks.clear();
        return;
    }
    for &s in all {
        if !picks.iter().any(|p| p.0 == s) {
            picks.push((s, first(s)));
        }
    }
}

/// What to send for `picks` with room on the desktop for `slots` (what it
/// holds less those 常駐 there): in the order picked, the first `slots`
/// out (making room as one adopted alone does, but never sending one
/// adopted with it to rest), the rest straight into 寵物窩.
fn adoptions(picks: &Picks, slots: u32) -> Vec<Msg> {
    let slots = slots as usize;
    picks
        .iter()
        .enumerate()
        .map(|(i, (s, coat))| Msg::Adopt {
            species: s.id().into(),
            coat: coat.clone(),
            rest: i >= slots,
            spare: if i < slots { i as u32 } else { 0 },
        })
        .collect()
}

/// One after another, this far apart (each baked as it comes out).
const ADOPT_EVERY: Duration = Duration::from_millis(500);

/// Adopt the cards picked: the pet process saves them as they come, one
/// every [`ADOPT_EVERY`], and the send timer reads them back (or, the pet
/// process not running, they are ours at once).
fn adopt_now(ui: &SettingsWindow, st: &mut State) {
    let picks = std::mem::take(&mut st.adopt_picks);
    for &(s, _) in &picks {
        set_portrait(ui, st, s, 0);
    }
    // At least one out, as when the desktop is all 常駐 one comes out
    // past it (see `Pets::seat`).
    let pinned = st.pets.pets.iter().filter(|p| p.on_desktop && p.pinned);
    let slots = st.settings.on_desktop.saturating_sub(pinned.count() as u32);
    st.adopt_queue.extend(adoptions(&picks, slots.max(1)));
    send_adoption(st);
    if !st.reachable {
        while let Some(msg) = st.adopt_queue.pop_front() {
            st.send(msg);
        }
    }
    show_picks(ui, st);
    ui.set_adopting(false);
    if !st.reachable {
        st.selected = st.pets.pets.last().map(|p| p.id);
        show_pet(ui, st);
    }
}

/// The next adoption waiting, once [`ADOPT_EVERY`] has gone by.
fn send_adoption(st: &mut State) {
    if st.adopt_sent.elapsed() < ADOPT_EVERY {
        return;
    }
    if let Some(msg) = st.adopt_queue.pop_front() {
        st.adopt_sent = Instant::now();
        st.send(msg);
    }
}

/// The adoption cards as picked: each picked card numbered, outlined and
/// showing its coats; the button's count, 「全部都要」 or 「全部取消」.
fn show_picks(ui: &SettingsWindow, st: &State) {
    use slint::Model as _;
    let rows = ui.get_species();
    for (i, s) in Species::ALL.into_iter().enumerate() {
        let Some(mut row) = rows.row_data(i) else {
            continue;
        };
        let at = st.adopt_picks.iter().position(|p| p.0 == s);
        let picked = at.map_or(0, |k| k as i32 + 1);
        let coat = at.map(|k| st.adopt_picks[k].1.clone()).unwrap_or_default();
        if row.picked == picked && row.coat == coat.as_str() {
            continue;
        }
        if (row.picked == 0) != (picked == 0) {
            row.coats = if picked > 0 {
                coat_rows(s, st.coats(s, s.forms()[0]))
            } else {
                ModelRc::default()
            };
        }
        row.picked = picked;
        row.coat = coat.into();
        rows.set_row_data(i, row);
    }
    let n = st.adopt_picks.len();
    ui.set_adopt_count(n as i32);
    ui.set_adopt_all_picked(n == Species::ALL.len());
}

/// Species `s`'s first coat, the one its card starts in.
fn first_coat(st: &State, s: Species) -> String {
    st.coats(s, s.forms()[0])
        .first()
        .map(|c| c.0.clone())
        .unwrap_or_default()
}

/// Store the boxes as they stand (another pet picked, the page or the
/// window left while typing), and show what was stored.
fn commit_fields(ui: &SettingsWindow, st: &mut State) {
    let everyone = commit_everyone(ui, st, &ui.get_everyone_you());
    ui.set_everyone_you(everyone);
    if st.pet().is_none() {
        return;
    }
    let name = commit_text(ui, st, false, &ui.get_pet_name());
    ui.set_pet_name(name);
    let you = commit_text(ui, st, true, &ui.get_pet_you());
    ui.set_pet_you(you);
}

fn edit(ui: &SettingsWindow, st: &mut State, f: impl FnOnce(&mut PetSave)) {
    let Some(p) = st.pet_mut() else {
        return;
    };
    f(p);
    p.sanitise();
    let p = p.clone();
    st.pet_dirty = true;
    if st
        .preview
        .as_ref()
        .is_some_and(|pv| pv.pet == p.id && pv.form != p.form())
    {
        // Another 「造型」, another model: the preview made afresh in it.
        make_preview(st, &p);
    }
    if let Some(species) = p.species() {
        ui.set_preview_line(body_line(species, p.chonk).into());
        let kind = st.kinds.get(species, p.form());
        if let Some(pv) = st.preview.as_mut().filter(|pv| pv.pet == p.id) {
            pv.renderer.set_chonk(p.chonk);
            if let Some(coat) = kind.model.coat(&p.coat) {
                pv.renderer.set_coat(coat);
            }
            pv.renderer.set_gaze(p.gaze());
            pv.anim.set_chonk(p.chonk);
            pv.anim.poke(chonkgene_core::Zone::Belly);
        }
    }
    show_rows(ui, st);
}

/// Fill `ui` from the saves in `data` and wire up every callback. The timers
/// must live as long as the window.
fn setup(
    ui: &SettingsWindow,
    data: DataDir,
    pet: Option<u64>,
) -> Result<(Rc<RefCell<State>>, [Timer; 2]), String> {
    let mut settings = store::load::<Settings>(&data.settings())
        .ok()
        .flatten()
        .unwrap_or_default();
    // The pet process upgrades and saves it first; this only covers a
    // settings window opened on its own.
    settings.upgrade();
    settings.sanitise();
    let mut pets = store::load::<Pets>(&data.pets())
        .ok()
        .flatten()
        .unwrap_or_default();
    pets.sanitise();
    let kinds = Kinds::load()?;
    let selected = pet.or_else(|| pets.pets.first().map(|p| p.id));
    let st = Rc::new(RefCell::new(State {
        data,
        settings,
        pets,
        kinds,
        selected,
        adopt_picks: Vec::new(),
        adopt_queue: VecDeque::new(),
        adopt_sent: Instant::now(),
        reachable: true,
        pet_dirty: false,
        settings_dirty: false,
        desk_at: Instant::now(),
        face: chonkgene_render::text::Face::ui(),
        chips: HashMap::new(),
        paint: Vec::new(),
        paint_unfolded: None,
        paint_open: None,
        pick: (0.0, 0.5),
        gaze_chips: Chips::default(),
        form_chips: Chips::default(),
        look_chips: Chips::default(),
        sounds: None,
        preview: None,
        view_fixed: false,
    }));

    {
        let mut st = st.borrow_mut();
        let s = st.settings.clone();
        ui.set_sound(s.sound);
        ui.set_volume(f32::from(s.volume) / 100.0);
        ui.set_irrational(s.irrational);
        ui.set_squabble(i32::from(s.squabble.min(2)));
        ui.set_taps(i32::from(s.taps.clamp(1, 2)) - 1);
        ui.set_language(
            Lang::ALL
                .iter()
                .position(|l| l.id() == s.language)
                .map_or(0, |i| i as i32 + 1),
        );
        use_language(ui, &mut st);
        ui.set_hide_fullscreen(s.hide_in_fullscreen);
        ui.set_own_scenes(s.own_scenes);
        ui.set_react_input(s.react_to_input);
        ui.set_start_login(s.start_at_login);
        ui.set_desktop_limit(s.on_desktop.min(i32::MAX as u32) as i32);
        ui.set_name_max(MAX_NAME as i32);
        ui.set_you_max(MAX_YOU as i32);
        let swatches = |range: std::ops::Range<usize>| {
            let row: Vec<Color> = colors::SWATCHES[range].iter().map(|&c| color(c)).collect();
            ModelRc::new(VecModel::from(row))
        };
        ui.set_swatches_a(swatches(0..10));
        ui.set_swatches_b(swatches(10..20));
        if let Some(dot) = rainbow(68) {
            ui.global::<Art>().set_rainbow(dot);
        }
        ui.set_everyone_you(s.you.clone().into());
        ui.set_rotate(rotate_index(s.rotate_minutes));
        ui.set_size_all(common_size(&st.pets));
        let path = st.data.path.display().to_string();
        let shown = if st.data.portable {
            trf("可攜模式：{path}", &[("path", &path)])
        } else {
            path
        };
        ui.set_data_path(shown.into());
        ui.set_version(env!("CARGO_PKG_VERSION").into());
        let species: Vec<SpeciesRow> = Species::ALL
            .into_iter()
            .map(|s| {
                let portrait = portrait(&st.kinds.first(s).model, 0);
                SpeciesRow {
                    id: s.id().into(),
                    label: s.label().into(),
                    blurb: blurb(s).into(),
                    portrait,
                    tint: tint(s),
                    coats: ModelRc::default(),
                    coat: SharedString::new(),
                    picked: 0,
                }
            })
            .collect();
        ui.set_species(ModelRc::new(VecModel::from(species)));
        if st.pets.pets.is_empty() {
            ui.set_adopting(true);
        }
        show_pet(ui, &mut st);
        if pet.is_some() {
            ask_for_name(ui);
        }
    }

    macro_rules! on {
        ($setter:ident, |$ui:ident, $st:ident $(, $arg:ident : $ty:ty)*| $body:block) => {{
            let weak = ui.as_weak();
            let st = st.clone();
            ui.$setter(move |$($arg: $ty),*| {
                let Some($ui) = weak.upgrade() else { return };
                let mut guard = st.borrow_mut();
                let $st = &mut *guard;
                $body
            });
        }};
    }

    on!(on_select_pet, |ui, st, id: SharedString| {
        // What was typed for the pet picked before is its own.
        commit_fields(&ui, st);
        let id = id.parse().ok();
        // Already picked (the second click of a double-click that makes it
        // 常駐): its page is as it was, nothing to build again.
        if id.is_some() && id == st.selected && !ui.get_adopting() {
            return;
        }
        st.selected = id;
        ui.set_adopting(false);
        ui.set_confirm_twin(SharedString::new());
        // Another pet's page opens with its colour rows folded.
        st.paint_unfolded = None;
        st.paint_open = None;
        show_pet(&ui, st);
    });
    on!(on_start_adopting, |ui, st| {
        commit_fields(&ui, st);
        ui.set_confirm_twin(SharedString::new());
        ui.set_adopting(true);
        for (s, _) in std::mem::take(&mut st.adopt_picks) {
            set_portrait(&ui, st, s, 0);
        }
        show_picks(&ui, st);
    });
    on!(on_pick_adopt_species, |ui, st, id: SharedString| {
        ui.set_confirm_twin(SharedString::new());
        if let Some(s) = Species::from_id(&id) {
            let first = first_coat(st, s);
            if !toggle_pick(&mut st.adopt_picks, s, &first) {
                // Put back: its card shows its first coat again.
                set_portrait(&ui, st, s, 0);
            }
            show_picks(&ui, st);
        }
    });
    on!(
        on_pick_adopt_coat,
        |ui, st, species: SharedString, id: SharedString| {
            let Some(s) = Species::from_id(&species) else {
                return;
            };
            if let Some(pick) = st.adopt_picks.iter_mut().find(|p| p.0 == s) {
                pick.1 = id.to_string();
                let coat = st.kinds.first(s).model.coat(&id).unwrap_or(0);
                set_portrait(&ui, st, s, coat);
                show_picks(&ui, st);
            }
        }
    );
    on!(on_adopt_all, |ui, st| {
        ui.set_confirm_twin(SharedString::new());
        let firsts: HashMap<Species, String> = Species::ALL
            .into_iter()
            .map(|s| (s, first_coat(st, s)))
            .collect();
        let before: Vec<Species> = st.adopt_picks.iter().map(|p| p.0).collect();
        pick_all(&mut st.adopt_picks, &Species::ALL, |s| firsts[&s].clone());
        // Those put back show their first coat again.
        for s in before {
            if !st.adopt_picks.iter().any(|p| p.0 == s) {
                set_portrait(&ui, st, s, 0);
            }
        }
        show_picks(&ui, st);
    });
    on!(on_adopt, |ui, st| {
        if st.adopt_picks.is_empty() {
            return;
        }
        // One more of a species already here: asked once (Roger's
        // thirty-third pass: 「會出現一次提示。若使用者仍堅持要，之後就不
        // 用再出現提示了」), all such species at once.
        if !st.settings.asked_twin {
            let have: Vec<(&str, Species)> = st
                .adopt_picks
                .iter()
                .filter_map(|&(s, _)| {
                    let p = st.pets.pets.iter().find(|p| p.species() == Some(s))?;
                    Some((p.name.as_str(), s))
                })
                .collect();
            let ask = match have.as_slice() {
                [] => None,
                [(name, s)] => Some(trf(
                    "你已經有{name}了，還要再帶一隻{species}回家嗎？",
                    &[("name", name), ("species", s.label())],
                )),
                many => {
                    let names: Vec<&str> = many.iter().map(|(_, s)| s.label()).collect();
                    Some(trf(
                        "家裡已經有{species}了，還要再各帶一隻回家嗎？",
                        &[("species", &names.join(tr("、")))],
                    ))
                }
            };
            if let Some(ask) = ask {
                ui.set_confirm_twin(ask.into());
                return;
            }
        }
        adopt_now(&ui, st);
    });
    on!(on_adopt_anyway, |ui, st| {
        ui.set_confirm_twin(SharedString::new());
        st.settings.asked_twin = true;
        st.send_settings();
        adopt_now(&ui, st);
    });
    // The name and 「牠怎麼叫你」 are stored when typing ends (Enter, a
    // click elsewhere), not at every key (Roger, 2026-11-19).
    ui.on_keep_first(|t, n| {
        t.chars()
            .take(usize::try_from(n).unwrap_or(0))
            .collect::<String>()
            .into()
    });
    for you in [false, true] {
        let weak = ui.as_weak();
        let st = st.clone();
        let store = move |t: SharedString| -> SharedString {
            let Some(ui) = weak.upgrade() else { return t };
            commit_text(&ui, &mut st.borrow_mut(), you, &t)
        };
        if you {
            ui.on_you_committed(store);
        } else {
            ui.on_name_committed(store);
        }
    }
    {
        let weak = ui.as_weak();
        let st = st.clone();
        ui.on_everyone_you_committed(move |t| {
            let Some(ui) = weak.upgrade() else { return t };
            commit_everyone(&ui, &mut st.borrow_mut(), &t)
        });
    }
    on!(on_commit_fields, |ui, st| {
        commit_fields(&ui, st);
    });
    on!(on_coat_picked, |ui, st, id: SharedString| {
        ui.set_coat(id.clone());
        edit(&ui, st, |p| p.coat = id.to_string());
        // 「跟毛色」's dots show the new coat's colours, its faces too.
        show_paint(&ui, st);
        if let Some(p) = st.pet().cloned() {
            show_gazes(&ui, st, &p);
            show_forms(&ui, st, &p);
        }
    });
    // Its 眼神, saved and shown at once (its 「造型」 chips wear it).
    on!(on_gaze_picked, |ui, st, id: SharedString| {
        ui.set_gaze(id.clone());
        edit(&ui, st, |p| p.gaze = id.to_string());
        if let Some(p) = st.pet().cloned() {
            show_forms(&ui, st, &p);
        }
    });
    // The mouse on the preview: the pet poked, or turned round (360°);
    // 「轉一圈」; 「固定視角」.
    on!(on_preview_down, |_ui,
                          st,
                          x: f32,
                          y: f32,
                          w: f32,
                          h: f32| {
        if let Some(pv) = &mut st.preview {
            preview_down(pv, (x, y), (w, h));
        }
    });
    on!(on_preview_pan_down, |_ui,
                              st,
                              x: f32,
                              y: f32,
                              w: f32,
                              h: f32| {
        if let Some(pv) = &mut st.preview {
            preview_pan_down(pv, (x, y), (w, h));
        }
    });
    on!(on_preview_moved, |ui, st, x: f32, y: f32| {
        if let Some(pv) = &mut st.preview {
            preview_moved(pv, (x, y));
            show_view(&ui, pv.view);
        }
    });
    // 縮放檢視 (Roger's forty-first pass): the wheel zooms about the
    // mouse, ＋ and － about the middle, the percentage back to fitted.
    {
        let weak = ui.as_weak();
        let st = st.clone();
        ui.on_preview_wheel(move |x, y, notches, w, h| {
            let Some(ui) = weak.upgrade() else {
                return false;
            };
            let window = ui.window().scale_factor();
            let mut st = st.borrow_mut();
            let Some(pv) = &mut st.preview else {
                return false;
            };
            let view = pv.view.zoomed(ZOOM_STEP.powf(notches), (x, y), (w, h));
            // At its closest or fitted already: the page scrolls instead.
            if view == pv.view {
                return false;
            }
            set_view(pv, view, window);
            show_view(&ui, pv.view);
            true
        });
    }
    on!(on_preview_zoom_step, |ui, st, step: i32, w: f32, h: f32| {
        let window = ui.window().scale_factor();
        if let Some(pv) = &mut st.preview {
            // The pet once it can be seen; the middle before.
            let face = pet_point(pv.renderer.pixmap())
                .filter(|_| pv.renderer.ready())
                .map_or((0.5 * w, 0.5 * h), |p| {
                    box_point(pv.renderer.size(), p, (w, h))
                });
            let view = match step {
                0 => View::FIT,
                _ => pv.view.centred(ZOOM_STEP.powi(step), face, (w, h)),
            };
            set_view(pv, view, window);
            show_view(&ui, pv.view);
        }
    });
    on!(on_preview_up, |_ui, st| {
        if let Some(pv) = &mut st.preview {
            preview_up(pv);
        }
    });
    on!(on_view_fixed_toggled, |_ui, st, on: bool| {
        st.view_fixed = on;
        if let Some(pv) = &mut st.preview {
            pv.turn.fix(on);
        }
    });
    on!(on_spin_round, |_ui, st| {
        if let Some(pv) = &mut st.preview {
            pv.turn.spin();
        }
    });
    // One of its sounds, played as on the desktop (the next take, at its
    // pitch, at the volume set; heard even with the sound switched off
    // there: asked for here), the preview acting it out.
    on!(on_sound_picked, |_ui, st, id: SharedString| {
        let Some(p) = st.pet().cloned() else { return };
        let (Some(species), Some(sound)) = (p.species(), sounds::sound_named(&id)) else {
            return;
        };
        let volume = f32::from(st.settings.volume) / 100.0;
        let pitch = chonkgene_core::sound::voice_pitch(p.size, p.chonk);
        st.sounds
            .get_or_insert_with(Sounds::new)
            .play_now(p.id, species, sound, volume, pitch);
        if let Some(pv) = st.preview.as_mut().filter(|pv| pv.pet == p.id) {
            act_out(pv, sound);
        }
    });
    // 「試試看」 opened over the window: its preview larger (fitted, drawn
    // sharper for it a moment later), on 動作; closed, what plays ends and
    // the page's preview is as it was, fitted.
    on!(on_playroom_open, |ui, st| {
        let window = ui.window().scale_factor();
        let touched = st.pet().and_then(|p| {
            let species = p.species()?;
            ui.set_hands(hand_groups(species, p.human, st.settings.taps));
            Some(Petting::new(p, species, &st.settings))
        });
        if let Some(pv) = &mut st.preview {
            pv.enlarge = PLAYROOM_ENLARGE;
            pv.petting = touched;
            set_view(pv, View::FIT, window);
            show_view(&ui, pv.view);
        }
        ui.set_playroom_tab(0);
        ui.set_playroom(true);
    });
    on!(on_playroom_close, |ui, st| {
        let window = ui.window().scale_factor();
        if let Some(pv) = &mut st.preview {
            if pv.trying.take().is_some() {
                tryout::reset(&mut pv.anim, &mut pv.renderer);
            }
            // Its 摸摸 over: your hands away, calm and awake again.
            if let Some(mut petting) = pv.petting.take() {
                petting.stop(&mut pv.anim);
                tryout::reset(&mut pv.anim, &mut pv.renderer);
            }
            if let Some(line) = pv.page_line.take() {
                ui.set_preview_line(line);
            }
            pv.enlarge = 1.0;
            set_view(pv, View::FIT, window);
            show_view(&ui, pv.view);
        }
        ui.set_trying(SharedString::new());
        ui.set_playroom(false);
    });
    // 「試試看」: played on the preview, its sound with it (as the 聲音
    // row's, heard with the sound off on the desktop: asked for here).
    // Nothing counts: the preview has no mind.
    on!(on_try_out, |ui, st, id: SharedString| {
        let Some(p) = st.pet().cloned() else { return };
        let Some(species) = p.species() else { return };
        // One of 摸摸's: its hand on the preview's pet.
        if let Some(hand) = petting::named(species, p.human, &id) {
            let Some(pv) = st.preview.as_mut().filter(|pv| pv.pet == p.id) else {
                return;
            };
            if pv.trying.take().is_some() {
                tryout::reset(&mut pv.anim, &mut pv.renderer);
            }
            pv.acting = None;
            if let Some(petting) = &mut pv.petting {
                petting.play(hand, &mut pv.anim, &pv.renderer);
                ui.set_trying(id);
            }
            return;
        }
        let Some(what) = tryout::named(species, &id) else {
            return;
        };
        // Held by her spells as long as on the desktop (its 法術時間).
        let spell = st.settings.spell_time_of(&p).factor();
        let Some(pv) = st.preview.as_mut().filter(|pv| pv.pet == p.id) else {
            return;
        };
        // Your hands away first.
        if let Some(petting) = &mut pv.petting {
            petting.stop(&mut pv.anim);
        }
        // Her spells in her own magic; another struck in a fox's plain one.
        let magic = if species == Species::Fox {
            pv.renderer.magic()
        } else {
            Default::default()
        };
        let (playing, sound) =
            tryout::Playing::start(what, species, &mut pv.anim, &mut pv.renderer, magic, spell);
        pv.trying = Some(playing);
        pv.acting = None;
        ui.set_trying(id);
        if let Some(sound) = sound {
            let volume = f32::from(st.settings.volume) / 100.0;
            let pitch = chonkgene_core::sound::voice_pitch(p.size, p.chonk);
            st.sounds
                .get_or_insert_with(Sounds::new)
                .play_now(p.id, species, sound, volume, pitch);
        }
    });
    // Its 「造型」, saved at once and the preview made in it (`edit`);
    // its coat dots and 眼神 faces in that form's colours.
    on!(on_form_picked, |ui, st, id: SharedString| {
        ui.set_form(id.clone());
        edit(&ui, st, |p| p.form = id.to_string());
        let Some(p) = st.pet().cloned() else { return };
        if let Some(species) = p.species() {
            ui.set_coats(coat_rows(species, st.coats(species, p.form())));
        }
        show_paint(&ui, st);
        show_gazes(&ui, st, &p);
    });
    // Her human form: kept in one form (she takes it at once), or free;
    // her hairdo and hair colour (seen in the preview if she is in it).
    on!(on_form_lock_picked, |ui, st, i: i32| {
        let lock = match i {
            1 => FormLock::Beast,
            2 => FormLock::Human,
            _ => FormLock::Free,
        };
        ui.set_form_lock(i);
        let mut morphed = false;
        edit(&ui, st, |p| {
            p.form_lock = lock;
            if let Some(human) = lock.keeps() {
                morphed = p.human != human;
                p.human = human;
            }
        });
        if morphed && let Some(p) = st.pet().cloned() {
            make_preview(st, &p);
        }
    });
    on!(on_hairdo_picked, |ui, st, i: i32| {
        let hairdo = HAIRDOS.get(i as usize).copied().unwrap_or(HAIRDOS[0]);
        edit(&ui, st, |p| p.hairdo = hairdo.to_string());
        let Some(p) = st.pet().cloned() else { return };
        show_human_looks(&ui, st, &p);
        if p.human {
            make_preview(st, &p);
        }
    });
    // Her 「人型造型」 (her hairdo stays what was picked, none picked the
    // look's own).
    on!(on_human_look_picked, |ui, st, id: SharedString| {
        edit(&ui, st, |p| p.human_look = id.to_string());
        let Some(p) = st.pet().cloned() else { return };
        show_human_looks(&ui, st, &p);
        show_paint(&ui, st);
        if p.human {
            make_preview(st, &p);
        }
    });
    // A colour row tapped on its line: opened to its dots (the one open
    // before folds, its picker closed), or folded if it was the one open.
    on!(on_paint_toggle, |ui, st, i: i32| {
        let Some(&row) = st.paint.get(i as usize) else {
            return;
        };
        st.paint_unfolded = (st.paint_unfolded != Some(row)).then_some(row);
        show_paint(&ui, st);
    });
    // Her colours: a dot picked (her own colour kept), 「恢復預設」, or
    // 「自訂」: her own colour picked and the picker opened under the row
    // (made from what the row shows if she has none yet); tapped again,
    // the picker closes.
    on!(on_paint_picked, |ui, st, i: i32, id: SharedString| {
        let Some(&row) = st.paint.get(i as usize) else {
            return;
        };
        st.paint_open = None;
        repaint(&ui, st, true, |p| row.pick(p, &id));
    });
    on!(on_paint_reset, |ui, st, i: i32| {
        let Some(&row) = st.paint.get(i as usize) else {
            return;
        };
        st.paint_open = None;
        repaint(&ui, st, true, |p| row.pick(p, ""));
    });
    on!(on_paint_own, |ui, st, i: i32| {
        let Some(&row) = st.paint.get(i as usize) else {
            return;
        };
        let Some(p) = st.pet().cloned() else {
            return;
        };
        if st.paint_open == Some(row) {
            st.paint_open = None;
            show_paint(&ui, st);
            return;
        }
        let own = row.own(&p).unwrap_or_else(|| {
            paint_model(st, &p, row).map_or([0xFF, 0x8F, 0xA3, 255], |m| {
                colors::shown(row, &p, &m)[if row == Row::Tails { 1 } else { 0 }]
            })
        });
        st.paint_open = Some(row);
        st.pick = colors::to_hue_light(own, st.pick.0);
        repaint(&ui, st, true, |p| row.set_own(p, own));
    });
    on!(on_paint_swatch, |ui, st, i: i32, k: i32| {
        let (Some(&row), Some(&c)) = (st.paint.get(i as usize), colors::SWATCHES.get(k as usize))
        else {
            return;
        };
        st.pick = colors::to_hue_light(c, st.pick.0);
        repaint(&ui, st, true, |p| row.set_own(p, c));
    });
    on!(on_paint_strip, |ui,
                         st,
                         i: i32,
                         h: f32,
                         l: f32,
                         done: bool| {
        let Some(&row) = st.paint.get(i as usize) else {
            return;
        };
        st.pick = (h, l);
        let c = colors::hue_light(h, l);
        repaint(&ui, st, done, |p| row.set_own(p, c));
    });
    on!(on_chonk_changed, |ui, st, v: f32| {
        edit(&ui, st, |p| p.chonk = v);
    });
    on!(on_size_changed, |ui, st, v: f32| {
        let v = (v * 10.0).round() / 10.0;
        ui.set_size(v);
        edit(&ui, st, |p| p.size = v);
        ui.set_size_all(common_size(&st.pets));
    });
    on!(on_trait_changed, |ui, st, which: i32, v: f32| {
        match which {
            0 => ui.set_ticklish(v),
            1 => ui.set_patience(v),
            _ => ui.set_energy(v),
        }
        edit(&ui, st, |p| match which {
            0 => p.ticklish = v,
            1 => p.patience = v,
            _ => p.energy = v,
        });
    });
    on!(on_sleep_step, |ui, st, which: i32, steps: i32| {
        edit(&ui, st, |p| {
            p.sleep = Some(step_sleep(p.sleep_hours(), which, steps))
        });
        if let Some(p) = st.pet() {
            show_sleep(&ui, p);
        }
    });
    on!(on_sleep_reset, |ui, st| {
        edit(&ui, st, |p| p.sleep = None);
        if let Some(p) = st.pet() {
            show_sleep(&ui, p);
        }
    });
    // Dragging names (Roger, 2026-11-19): each carries its pet's id.
    ui.on_drag_data(slint::DataTransfer::from);
    on!(on_pet_dropped, |ui,
                         st,
                         data: slint::DataTransfer,
                         to_desk: bool,
                         on: SharedString,
                         after: bool| {
        let Some(id) = data.plain_text().ok().and_then(|t| t.parse::<u64>().ok()) else {
            return;
        };
        let on: Option<u64> = on.parse().ok();
        // On its own name: it stays where it is.
        if on == Some(id) {
            return;
        }
        // On a name: before it, or (its right half) before the one after
        // it, none after the last.
        let side: Vec<u64> = st
            .pets
            .pets
            .iter()
            .filter(|p| p.on_desktop == to_desk)
            .map(|p| p.id)
            .collect();
        let before = on.and_then(|o| {
            let i = side.iter().position(|&x| x == o)?;
            if after {
                side.get(i + 1).copied()
            } else {
                Some(o)
            }
        });
        if before == Some(id) {
            return;
        }
        st.desk_at = Instant::now();
        // Onto a full desktop: the last one out goes to rest (換班); all
        // of them 常駐, the limit makes room. The pet process takes the
        // list as it is now.
        let over = st.pets.seat(id, to_desk, before, st.settings.on_desktop) == Room::Over;
        let roster = st.pets.roster();
        st.send(Msg::Roster(roster));
        if over {
            st.settings.on_desktop = st.pets.out() as u32;
            ui.set_desktop_limit(st.settings.on_desktop.min(i32::MAX as u32) as i32);
            st.send_settings();
        }
        st.selected = Some(id);
        show_pet(&ui, st);
    });
    on!(on_pin_pet, |ui, st, id: SharedString| {
        let Ok(id) = id.parse::<u64>() else { return };
        let Some(pinned) = st
            .pets
            .pets
            .iter()
            .find(|p| p.id == id && p.on_desktop)
            .map(|p| p.pinned)
        else {
            return;
        };
        st.desk_at = Instant::now();
        st.pets.pin(id, !pinned);
        let roster = st.pets.roster();
        st.send(Msg::Roster(roster));
        show_rows(&ui, st);
    });
    on!(on_rotate_picked, |_ui, st, i: i32| {
        let i = usize::try_from(i)
            .unwrap_or(0)
            .min(ROTATE_CHOICES.len() - 1);
        st.settings.rotate_minutes = ROTATE_CHOICES[i];
        st.send_settings();
    });
    on!(on_shift_now, |_ui, st| {
        st.send(Msg::ShiftNow);
    });
    on!(on_release, |ui, st| {
        let Some(id) = st.selected else { return };
        st.send(Msg::Release(id));
        st.pets.pets.retain(|p| p.id != id);
        st.selected = st.pets.pets.first().map(|p| p.id);
        if st.pets.pets.is_empty() {
            ui.set_adopting(true);
        }
        show_pet(&ui, st);
    });
    on!(on_sound_toggled, |_ui, st, v: bool| {
        st.settings.sound = v;
        st.send_settings();
    });
    on!(on_volume_changed, |_ui, st, v: f32| {
        // Dragging sends at most every SEND_EVERY, via the send timer.
        st.settings.volume = (v * 100.0).round().clamp(0.0, 100.0) as u8;
        st.settings_dirty = true;
    });
    on!(on_irrational_toggled, |ui, st, v: bool| {
        st.settings.irrational = v;
        // The pet's own skit and spell chips lock and unlock with it.
        show_switches(&ui, st);
        st.send_settings();
    });
    on!(on_squabble_picked, |_ui, st, i: i32| {
        st.settings.squabble = i.clamp(0, 2) as u8;
        st.send_settings();
    });
    on!(on_taps_picked, |_ui, st, i: i32| {
        st.settings.taps = i.clamp(0, 1) as u8 + 1;
        st.send_settings();
    });
    on!(on_language_picked, |ui, st, i: i32| {
        st.settings.language = usize::try_from(i - 1)
            .ok()
            .and_then(|i| Lang::ALL.get(i))
            .map_or(String::new(), |l| l.id().to_string());
        st.send_settings();
        use_language(&ui, st);
        show_pet(&ui, st);
    });
    on!(on_hide_fullscreen_toggled, |_ui, st, v: bool| {
        st.settings.hide_in_fullscreen = v;
        st.send_settings();
    });
    on!(on_own_scenes_toggled, |ui, st, v: bool| {
        st.settings.own_scenes = v;
        // The pet's own scene chips lock and unlock with it.
        show_switches(&ui, st);
        st.send_settings();
    });
    // A switch for everyone (Roger's forty-first pass, item 2), and one
    // pet's own.
    on!(
        on_switch_toggled,
        |ui, st, group: SharedString, id: SharedString| {
            if flip_everyone(&mut st.settings, &group, &id) {
                show_switches(&ui, st);
                st.send_settings();
            }
        }
    );
    on!(
        on_pet_switch_toggled,
        |ui, st, group: SharedString, id: SharedString| {
            let mut flipped = false;
            edit(&ui, st, |p| flipped = flip_pet(p, &group, &id));
            if flipped {
                show_switches(&ui, st);
            }
        }
    );
    // 法術時間 (Roger's forty-second pass, item 3): everyone's, and a
    // pet's own or 「跟大家一樣」.
    on!(on_spell_time_picked, |ui, st, i: i32| {
        if let Some(t) = spell_time_at(i) {
            st.settings.spell_time = t.id().to_string();
            show_switches(&ui, st);
            st.send_settings();
        }
    });
    on!(on_pet_spell_time_picked, |ui, st, i: i32| {
        let own = spell_time_at(i - 1).map_or(String::new(), |t| t.id().to_string());
        edit(&ui, st, |p| p.spell_time = own);
        show_switches(&ui, st);
    });
    on!(on_react_input_toggled, |_ui, st, v: bool| {
        st.settings.react_to_input = v;
        st.send_settings();
    });
    on!(on_start_login_toggled, |_ui, st, v: bool| {
        st.settings.start_at_login = v;
        st.send_settings();
    });
    on!(on_desktop_limit_changed, |ui, st, v: i32| {
        st.desk_at = Instant::now();
        st.settings.on_desktop = v.max(1) as u32;
        ui.set_desktop_limit(v.max(1));
        // Pets go to rest or come out at once, here as on the desktop.
        let cap = st.settings.on_desktop;
        if st.pets.fit_to(cap) {
            show_rows(&ui, st);
        }
        st.send_settings();
    });
    on!(on_size_all_picked, |ui, st, pct: i32| {
        let size = pct as f32 / 100.0;
        for p in &mut st.pets.pets {
            p.size = size;
        }
        ui.set_size_all(pct);
        if st.pet().is_some() {
            ui.set_size(size);
        }
        st.send(Msg::SizeAll(size));
    });
    on!(on_open_folder, |_ui, st| {
        open_folder(&st.data.path);
    });
    on!(on_remove_traces, |ui, st| {
        st.settings.start_at_login = false;
        ui.set_start_login(false);
        st.send_settings();
        st.send(Msg::RemoveTraces);
        ui.set_notice(
            trf(
                "已移除開機自動啟動和應用程式選單的捷徑。要完全移除，請結束肉肉賴桌，再刪除這個資料夾：{path}",
                &[("path", &st.data.path.display().to_string())],
            )
            .into(),
        );
    });

    // Preview animation, debounced sending, and noticing when the pets are gone.
    let preview_timer = Timer::default();
    {
        let weak = ui.as_weak();
        let st = st.clone();
        preview_timer.start(TimerMode::Repeated, PREVIEW_TICK, move || {
            if let Some(ui) = weak.upgrade() {
                let mut st = st.borrow_mut();
                take_chips(&ui, &mut st);
                tick_preview(&ui, &mut st);
            }
        });
    }
    let send_timer = Timer::default();
    {
        let weak = ui.as_weak();
        let st = st.clone();
        let mut last_count = usize::MAX;
        send_timer.start(TimerMode::Repeated, SEND_EVERY, move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = st.borrow_mut();
            if st.settings_dirty {
                st.settings_dirty = false;
                st.send_settings();
            }
            if st.pet_dirty {
                st.pet_dirty = false;
                if let Some(p) = st.pet().cloned() {
                    st.send(Msg::Pet(Box::new(p)));
                }
            }
            send_adoption(&mut st);
            if !st.reachable {
                // Not running: what is left of a batch, ours at once.
                while let Some(msg) = st.adopt_queue.pop_front() {
                    st.send(msg);
                }
                ui.set_notice(
                    tr("肉肉賴桌目前沒有在執行。改動已經存起來，下次開啟時套用。").into(),
                );
            }
            // Pick up pets the pet process just adopted.
            if st.reachable
                && let Ok(Some(mut fresh)) = store::load::<Pets>(&st.data.pets())
            {
                fresh.sanitise();
                if fresh.pets.len() != st.pets.pets.len() && fresh.pets.len() != last_count {
                    last_count = fresh.pets.len();
                    let newest = fresh.pets.last().map(|p| p.id);
                    let grew = fresh.pets.len() > st.pets.pets.len();
                    st.pets = fresh;
                    if grew {
                        st.selected = newest;
                    }
                    show_pet(&ui, &mut st);
                } else if !st.pet_dirty {
                    // Who is where changed in the pet process (隨機輪班):
                    // take it, unless a change of ours is still on its way.
                    if st.desk_at.elapsed() > DESK_SETTLE {
                        let roster = fresh.roster();
                        if st.pets.take_roster(&roster) {
                            show_rows(&ui, &mut st);
                        }
                    }
                    // Sizes changed for everyone at once (「大家的大小」 from
                    // the menu or the tray): take them, unless an edit of
                    // ours is still on its way.
                    let mut changed = false;
                    for p in &mut st.pets.pets {
                        if let Some(f) = fresh.pets.iter().find(|f| f.id == p.id)
                            && (f.size - p.size).abs() > 1e-3
                        {
                            p.size = f.size;
                            changed = true;
                        }
                    }
                    if changed {
                        if let Some(size) = st.pet().map(|p| p.size) {
                            ui.set_size(size);
                        }
                        ui.set_size_all(common_size(&st.pets));
                    }
                }
            }
        });
    }

    Ok((st, [preview_timer, send_timer]))
}

pub fn run(data: Option<PathBuf>, pet: Option<u64>) -> Result<(), String> {
    let data = DataDir::locate(data).map_err(|e| format!("cannot find the data folder: {e}"))?;
    let ui = SettingsWindow::new().map_err(|e| e.to_string())?;
    let (st, _timers) = setup(&ui, data, pet)?;
    let _repaints = repaint_when_shown(&ui);
    let _restored = repaint_when_restored(&ui);
    let _front = come_forward_when_asked(&ui, &st);
    let _icon = use_program_icon(&ui);
    ui.run().map_err(|e| e.to_string())?;
    let mut st = st.borrow_mut();
    // Closed while typing: what was typed is kept.
    commit_fields(&ui, &mut st);
    if st.settings_dirty {
        st.send_settings();
    }
    if st.pet_dirty
        && let Some(p) = st.pet().cloned()
    {
        st.send(Msg::Pet(Box::new(p)));
    }
    Ok(())
}

/// Opened on a pet from its menu's 設定… (Roger's twenty-sixth pass, item
/// 1: renaming lives here now): its page, the name box focused and its
/// text selected, ready to type over.
fn ask_for_name(ui: &SettingsWindow) {
    ui.set_tab(0);
    ui.set_name_focus(true);
}

/// What the pet process asks of an open settings window, a line on our
/// stdin each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// `show`, or `show <pet id>`: come to the front (its 「設定…」 was
    /// used again), on that pet.
    Show(Option<u64>),
    /// `quit`: the pets are quitting (結束肉肉賴桌), so the window closes
    /// too, keeping what was typed (Roger, 2026-11-20: it stayed open).
    Quit,
}

/// The ask on one line of our stdin, if it is one.
fn asked(line: &str) -> Option<Asked> {
    let mut words = line.split_whitespace();
    match words.next()? {
        "show" => Some(Asked::Show(words.next().and_then(|w| w.parse().ok()))),
        "quit" => Some(Asked::Quit),
        _ => None,
    }
}

/// The pet process asks things of an open settings window on our stdin
/// (see [`Asked`]). A thread reads the lines; a timer acts on them in the
/// UI thread: to come forward, restore the window if it was minimised,
/// bring it to the front, select the pet; to quit, end the event loop.
fn come_forward_when_asked(ui: &SettingsWindow, st: &Rc<RefCell<State>>) -> Timer {
    let (tx, rx) = std::sync::mpsc::channel::<Asked>();
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let Some(ask) = asked(&line) else {
                continue;
            };
            if tx.send(ask).is_err() {
                break;
            }
        }
    });
    let timer = Timer::default();
    let weak = ui.as_weak();
    let st = st.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(150), move || {
        let Some(ui) = weak.upgrade() else { return };
        while let Ok(ask) = rx.try_recv() {
            let pet = match ask {
                Asked::Show(pet) => pet,
                Asked::Quit => {
                    let _ = slint::quit_event_loop();
                    return;
                }
            };
            ui.window().set_minimized(false);
            chonkgene_platform::bring_to_front(&ui.window().window_handle());
            if let Some(id) = pet {
                let mut st = st.borrow_mut();
                st.selected = Some(id);
                ui.set_adopting(false);
                show_pet(&ui, &mut st);
                ask_for_name(&ui);
            }
            // A restored window may come back with its picture lost.
            ui.set_repaint(ui.get_repaint().wrapping_add(1));
        }
    });
    timer
}

/// Repaint the whole window a few times just after it opens. On Windows the
/// software renderer only redraws what changed, and the first frame can be
/// drawn before the window is on screen and lost, leaving it black until
/// something scrolled. (A restore after minimising does not get one either
/// on Windows: see `repaint_when_restored`.)
fn repaint_when_shown(ui: &SettingsWindow) -> [Timer; 3] {
    [100, 600, 1500].map(|ms| {
        let ui = ui.as_weak();
        let t = Timer::default();
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                if let Some(ui) = ui.upgrade() {
                    ui.set_repaint(ui.get_repaint().wrapping_add(1));
                }
            },
        );
        t
    })
}

/// Repaint the whole window after it comes back from being minimised
/// (Roger's seventeenth pass, item 1: on Windows only the preview, which
/// moves, was drawn again; everything else stayed blank). Watched four
/// times a second, with any change of size as well; repainted at once and
/// twice more as it settles.
fn repaint_when_restored(ui: &SettingsWindow) -> Timer {
    let timer = Timer::default();
    let weak = ui.as_weak();
    let mut was_minimized = false;
    let mut was_size = None;
    let mut pending: Vec<std::time::Instant> = Vec::new();
    timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        let Some(ui) = weak.upgrade() else { return };
        let minimized = ui.window().is_minimized();
        let size = ui.window().size();
        let now = std::time::Instant::now();
        // Restored, or resized (if the backend did not say it was
        // minimised, its size still changed, to nothing and back).
        let resized = was_size.is_some_and(|s| s != size);
        was_size = Some(size);
        if (was_minimized && !minimized) || resized {
            pending = [0, 300, 900]
                .map(|ms| now + Duration::from_millis(ms))
                .to_vec();
        }
        was_minimized = minimized;
        let due = pending.iter().filter(|t| **t <= now).count();
        if due > 0 {
            pending.retain(|t| *t > now);
            ui.set_repaint(ui.get_repaint().wrapping_add(1));
        }
    });
    timer
}

/// The window's icon (PLAN §1.9, "Program icon"). Windows loads the exe's
/// own icon at its title-bar and Alt-Tab sizes, which needs the window to
/// exist, so it is tried as the window comes up; a single image given to
/// Slint would be squeezed down for the title bar instead.
fn use_program_icon(ui: &SettingsWindow) -> [Timer; 3] {
    if !cfg!(windows) {
        let px = 256;
        let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&brand::rgba(px), px, px);
        ui.set_window_icon(Image::from_rgba8(buf));
    }
    [0, 100, 600].map(|ms| {
        let ui = ui.as_weak();
        let t = Timer::default();
        if cfg!(windows) {
            t.start(
                TimerMode::SingleShot,
                Duration::from_millis(ms),
                move || {
                    if let Some(ui) = ui.upgrade() {
                        chonkgene_platform::use_exe_icon(&ui.window().window_handle());
                    }
                },
            );
        }
        t
    })
}

pub fn open_folder(path: &std::path::Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(not(windows))]
    let cmd = "xdg-open";
    if let Err(e) = std::process::Command::new(cmd).arg(path).spawn() {
        eprintln!("cannot open {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chonkgene_core::i18n;

    /// The 眼神 row's words (PLAN §8, the thirty-second pass) are there in
    /// Japanese and English.
    #[test]
    fn sleeping_hours_step_by_half_hours_round_the_clock() {
        assert_eq!(clock(1.0), "01:00");
        assert_eq!(clock(16.5), "16:30");
        assert_eq!(clock(24.0), "00:00");
        assert_eq!(step_sleep((1.0, 16.0), 0, 1), (1.5, 16.0));
        assert_eq!(step_sleep((1.0, 16.0), 1, -1), (1.0, 15.5));
        // Round midnight.
        assert_eq!(step_sleep((0.0, 7.0), 0, -1), (23.5, 7.0));
        assert_eq!(step_sleep((23.0, 23.5), 1, 1), (23.0, 0.0));
        // Never down to nothing: over the other end.
        assert_eq!(step_sleep((1.0, 1.5), 0, 1), (2.0, 1.5));
        assert_eq!(step_sleep((1.0, 1.5), 1, -1), (1.0, 0.5));
    }

    /// Roger's forty-third pass: 「領養新寵物可以複選」.
    #[test]
    fn adoption_cards_pick_and_put_back_in_order() {
        let mut picks = Picks::new();
        assert!(toggle_pick(&mut picks, Species::Fox, "white"));
        assert!(toggle_pick(&mut picks, Species::Chick, "yellow"));
        assert!(toggle_pick(&mut picks, Species::Shiba, "tan"));
        // Put back: the others keep their order.
        assert!(!toggle_pick(&mut picks, Species::Chick, "yellow"));
        assert_eq!(
            picks,
            [
                (Species::Fox, "white".into()),
                (Species::Shiba, "tan".into())
            ]
        );
        // Picked again: last now, in its first coat.
        assert!(toggle_pick(&mut picks, Species::Chick, "yellow"));
        assert_eq!(picks.last(), Some(&(Species::Chick, "yellow".into())));
    }

    /// 「全部都要」: every species after those picked; once all are picked,
    /// 「全部取消」 puts them all back.
    #[test]
    fn all_of_them_picks_every_species_then_none() {
        let first = |s: Species| format!("{}-1", s.id());
        let mut picks = vec![(Species::Fox, "night".to_string())];
        pick_all(&mut picks, &Species::ALL, first);
        assert_eq!(picks.len(), Species::ALL.len());
        // The one picked first keeps its place and coat.
        assert_eq!(picks[0], (Species::Fox, "night".into()));
        let rest: Vec<Species> = picks[1..].iter().map(|p| p.0).collect();
        let want: Vec<Species> = Species::ALL
            .into_iter()
            .filter(|s| *s != Species::Fox)
            .collect();
        assert_eq!(rest, want);
        assert!(picks[1..].iter().all(|(s, c)| *c == first(*s)));
        pick_all(&mut picks, &Species::ALL, first);
        assert!(picks.is_empty());
    }

    /// The first ones picked come out, as many as the desktop holds; the
    /// rest rest.
    #[test]
    fn adoptions_past_the_desktop_rest() {
        let picks: Picks = [Species::Chick, Species::Fox, Species::Shiba]
            .map(|s| (s, "a".to_string()))
            .into();
        let rests = |cap| {
            adoptions(&picks, cap)
                .into_iter()
                .map(|m| match m {
                    Msg::Adopt { rest, .. } => rest,
                    other => panic!("{other:?}"),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(rests(2), [false, false, true]);
        assert_eq!(rests(7), [false, false, false]);
        assert!(matches!(
            &adoptions(&picks, 1)[1],
            Msg::Adopt { species, coat, rest: true, .. } if species == "fox" && coat == "a"
        ));
        // Those out spare the ones out before them.
        let spares: Vec<u32> = adoptions(&picks, 2)
            .into_iter()
            .map(|m| match m {
                Msg::Adopt { spare, .. } => spare,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(spares, [0, 1, 0]);
    }

    #[test]
    fn the_gaze_row_speaks_every_language() {
        let words = Gaze::ALL
            .map(|g| match g {
                Gaze::Innocent => "無辜",
                Gaze::Jaded => "厭世",
                Gaze::Sly => "奸詐",
                Gaze::Sleepy => "睏睏",
                Gaze::Dopey => "呆萌",
            })
            .into_iter()
            .chain(["眼神", "跟物種一樣"]);
        for zh in words {
            for lang in [Lang::En, Lang::Ja] {
                assert_ne!(i18n::tr_in(lang, zh), zh, "{zh} in {lang:?}");
            }
        }
    }

    /// Each pet's page has only the switches that are about it.
    #[test]
    fn a_page_has_the_switches_about_its_pet() {
        let has = |s: Species, t: Together| pet_together(s).contains(&t);
        assert!(has(Species::Panda, Together::PushHands) && has(Species::Panda, Together::Afraid));
        assert!(has(Species::Fox, Together::Afraid) && !has(Species::Fox, Together::PushHands));
        assert!(has(Species::Shiba, Together::PushHands) && !has(Species::Shiba, Together::Afraid));
        assert_eq!(pet_notices(Species::Panda), [Notice::Welcome, Notice::Lazy]);
        assert_eq!(
            pet_notices(Species::BlackBear),
            [Notice::Welcome, Notice::Autumn]
        );
        assert_eq!(pet_notices(Species::Koala), [Notice::Welcome]);
        assert_eq!(
            pet_notices(Species::Fold),
            [Notice::Welcome, Notice::Bonk, Notice::Stare]
        );
        assert_eq!(pet_notices(Species::Duck), [Notice::Welcome, Notice::Alone]);
        assert_eq!(
            pet_notices(Species::Owl),
            [
                Notice::Welcome,
                Notice::Bang,
                Notice::Dusk,
                Notice::Squabble
            ]
        );
        assert!(has(Species::Koala, Together::Wash) && !has(Species::Owl, Together::Wash));
        assert!(has(Species::Shiba, Together::Invite) && has(Species::Fold, Together::Invite));
        assert!(!has(Species::Fox, Together::Invite));
        assert!(has(Species::Fox, Together::Herd) && has(Species::Chick, Together::Herd));
        assert!(!has(Species::Shiba, Together::Herd));
        assert!(Species::ALL.iter().all(|&s| has(s, Together::Heap)));
        assert!(has(Species::Chick, Together::Follow) && !has(Species::Koala, Together::Follow));
        assert_eq!(
            pet_notices(Species::Shiba),
            [Notice::Welcome, Notice::Call, Notice::Balk]
        );
        assert!(pet_notices(Species::Rabbit).contains(&Notice::Alarm));
        assert!(pet_notices(Species::GuineaPig).contains(&Notice::Bang));
    }

    /// Roger's forty-second pass, item 2: every one of the fox's own
    /// spells, her 狐火 among them (second, as on her menu), switched off
    /// and on again by its chip, for everyone and for her; her 狐火 no
    /// longer among the scenes' chips.
    #[test]
    fn every_spell_of_hers_is_switched_by_its_chip() {
        use slint::Model as _;
        let ids = |m: ModelRc<Chip>| -> Vec<String> { m.iter().map(|c| c.id.into()).collect() };
        let all = ids(spell_chips(Spell::ALL, &Off::default(), None));
        assert_eq!(all, ["freeze", "foxfire", "zap", "gravity"]);
        assert!(
            ids(chips(Scene::ALL, &Off::default(), None))
                .iter()
                .all(|id| id != "foxfire")
        );
        assert!(ids(spell_chips(&[], &Off::default(), None)).is_empty());
        let mut s = Settings::default();
        let mut rng = fastrand::Rng::with_seed(1);
        let mut fox = PetSave::adopt(1, Species::Fox, "", &mut rng);
        for id in &all {
            assert!(flip_everyone(&mut s, "spell", id), "{id}");
            assert!(flip_pet(&mut fox, "spell", id), "{id}");
            let chips = spell_chips(Spell::ALL, &s.spells_off, None);
            assert!(
                chips.iter().any(|c| c.id == id.as_str() && !c.on),
                "{id} off"
            );
        }
        assert!(!s.own_scenes().has(Scene::Foxfire));
        assert!(!fox.own_scenes().has(Scene::Foxfire));
        assert!(!s.spells(&fox).any(), "the director casts none of them");
        for id in &all {
            flip_everyone(&mut s, "spell", id);
            flip_pet(&mut fox, "spell", id);
        }
        assert!(s.spells_off.0.is_empty() && fox.spells_off.0.is_empty());
        assert!(s.own_scenes().has(Scene::Foxfire) && fox.own_scenes().has(Scene::Foxfire));
        assert!(!flip_everyone(&mut s, "spell", "no-such-spell"));
    }

    /// 「像人一樣」 (Roger's forty-second pass, item 6): the owl's book
    /// switched off and on by its chip, for everyone and for it; greyed on
    /// its page when off for everyone; and every word of it in Japanese and
    /// English.
    #[test]
    fn the_owls_book_is_switched_by_its_chip() {
        use chonkgene_core::switch::On;
        use slint::Model as _;
        let mut s = Settings::default();
        let mut rng = fastrand::Rng::with_seed(1);
        let mut owl = PetSave::adopt(1, Species::Owl, "", &mut rng);
        let on = |s: &Settings, p: &PetSave| -> On<Pastime> {
            s.pastimes_off.on().and(p.pastimes_off.on())
        };
        assert!(on(&s, &owl).has(Pastime::Read));
        assert!(flip_pet(&mut owl, "pastime", "read"));
        assert!(!on(&s, &owl).has(Pastime::Read));
        assert!(flip_pet(&mut owl, "pastime", "read"));
        assert!(flip_everyone(&mut s, "pastime", "read"));
        assert!(!on(&s, &owl).has(Pastime::Read));
        let chip = chips(
            Species::Owl.pastimes(),
            &owl.pastimes_off,
            Some(&s.pastimes_off),
        )
        .row_data(0)
        .unwrap();
        assert!(chip.on && chip.locked, "its own on, greyed");
        assert!(flip_everyone(&mut s, "pastime", "read"));
        assert!(s.pastimes_off.0.is_empty() && owl.pastimes_off.0.is_empty());
        assert!(!flip_everyone(&mut s, "pastime", "no-such-thing"));
        // Every species has one: the group is on every pet's page.
        for s in Species::ALL {
            assert!(!s.pastimes().is_empty(), "{s:?}");
        }
        for zh in [
            "像人一樣",
            "貓頭鷹看書",
            "牠像人一樣會做的事",
            "每種寵物都有自己像人一樣的事，每隻隔兩到五分鐘做一次，同時最多三隻。關掉的就不會做。",
        ] {
            for lang in [Lang::En, Lang::Ja] {
                assert_ne!(i18n::tr_in(lang, zh), zh, "{zh} in {lang:?}");
            }
        }
    }

    /// 「會被法術影響」 by its switch (everyone's) and chip (a pet's, greyed
    /// with everyone's off), and 法術時間's choices (Roger's forty-second
    /// pass, item 3), each its own setting.
    #[test]
    fn her_spells_reach_and_time_are_set_here() {
        use slint::Model as _;
        let mut s = Settings::default();
        let mut rng = fastrand::Rng::with_seed(1);
        let mut p = PetSave::adopt(1, Species::Shiba, "red", &mut rng);
        assert!(flip_pet(&mut p, "reach", "spells"));
        assert!(!s.spelled(&p));
        assert!(flip_pet(&mut p, "reach", "spells"));
        assert!(flip_everyone(&mut s, "reach", "spells"));
        assert!(!s.spelled(&p));
        let chip = chips(Reach::ALL, &p.reach_off, Some(&s.reach_off))
            .row_data(0)
            .unwrap();
        assert!(chip.on && chip.locked, "its own on, greyed");
        assert!(!flip_everyone(&mut s, "reach", "no-such"));
        for (i, t) in SpellTime::ALL.into_iter().enumerate() {
            assert_eq!(spell_time_at(i as i32), Some(t));
            assert_eq!(spell_time_index(t), i as i32);
        }
        assert_eq!(spell_time_at(-1), None, "「跟大家一樣」 on a pet's page");
        assert_eq!(spell_time_at(3), None);
        for zh in ["會被法術影響", "法術時間", "跟大家一樣", "短", "普通", "長"]
        {
            for lang in [Lang::En, Lang::Ja] {
                assert_ne!(i18n::tr_in(lang, zh), zh, "{zh} in {lang:?}");
            }
        }
    }

    /// The 「造型」 row's words are there in Japanese and English.
    #[test]
    fn the_form_row_speaks_every_language() {
        let words = ["造型", "原畫", "肉肉", "萌版", "戴帽子", "不頂柚子"];
        for zh in words {
            for lang in [Lang::En, Lang::Ja] {
                assert_ne!(i18n::tr_in(lang, zh), zh, "{zh} in {lang:?}");
            }
        }
        for f in Form::ALL {
            assert!(!form_label(f).is_empty());
        }
    }

    /// Every coat of every pet, in each of its forms, has its own name
    /// under its dot (the sand cat's and the red panda's were 其他).
    #[test]
    fn every_coat_has_a_name() {
        let kinds = Kinds::load().unwrap();
        for s in Species::ALL {
            for &f in s.forms() {
                for c in &kinds.get(s, f).model.coats {
                    let name = coat_label(s, &c.name);
                    assert_ne!(name, tr("其他"), "{s:?} {f:?} {}", c.name);
                }
            }
        }
        // The same name, a different coat on a different pet.
        assert_ne!(
            coat_label(Species::SandCat, "pale"),
            coat_label(Species::RedPanda, "pale")
        );
        assert_ne!(
            coat_label(Species::SandCat, "grey"),
            coat_label(Species::Munchkin, "grey")
        );
    }

    /// A picture is cut to what is drawn on it, a margin round.
    #[test]
    fn a_form_chip_is_cut_to_the_pet() {
        let mut pm = tiny_skia::Pixmap::new(50, 40).unwrap();
        let paint = tiny_skia::Paint::default();
        let rect = tiny_skia::Rect::from_xywh(20.0, 10.0, 8.0, 5.0).unwrap();
        pm.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
        let cut = trimmed(&pm, 2).unwrap();
        assert_eq!((cut.width(), cut.height()), (12, 9));
        assert!(trimmed(&tiny_skia::Pixmap::new(5, 5).unwrap(), 2).is_none());
    }

    #[test]
    fn a_gaze_chip_has_round_corners() {
        let mut pm = tiny_skia::Pixmap::new(40, 40).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(200, 100, 50, 255));
        round_corners(&mut pm, 12.0);
        let alpha = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(39, 39), 0);
        assert_eq!(alpha(20, 20), 255);
        assert_eq!(alpha(20, 0), 255, "the edges between the corners stay");
    }

    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, WindowAdapter};

    struct Headless(Rc<MinimalSoftwareWindow>);

    thread_local! {
        /// The headless platform's clock, moved on by the tests (`pass`):
        /// a click, a drag (names sliding aside to make room) and a
        /// double-click are timed alike however busy the machine is. On
        /// the wall clock the drag test dropped the name elsewhere in a
        /// release build, and now and then in a busy debug run.
        static CLOCK: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
    }

    /// How long a test waits for chips drawn on another thread: only ever
    /// reached if they never come. (60 s were not enough on two cores
    /// without a GPU, beside the other tests: by all signs what kept CI's
    /// x86 machine red, 2026-12-25 to 28.)
    const NEVER: Duration = Duration::from_secs(600);

    /// Time passing for the headless platform.
    fn pass(d: Duration) {
        CLOCK.with(|c| c.set(c.get() + d));
    }

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }

        fn duration_since_start(&self) -> Duration {
            CLOCK.with(std::cell::Cell::get)
        }
    }

    /// 「隨機輪班」 shows the choice a stored interval is (15 minutes one of
    /// them since Roger found the others too long, 2026-11-20), and a
    /// hand-edited one as the nearest; only 0 is off.
    #[test]
    fn the_rotation_interval_shows_as_its_choice() {
        assert_eq!(ROTATE_CHOICES, [0, 15, 30, 60, 180]);
        for (i, &m) in ROTATE_CHOICES.iter().enumerate() {
            assert_eq!(rotate_index(m), i as i32);
        }
        assert_eq!(rotate_index(20), 1);
        assert_eq!(rotate_index(1), 1, "on, however short");
        assert_eq!(rotate_index(500), 4);
    }

    /// The pet process quitting tells an open settings window to close
    /// (Roger, 2026-11-20: quit from the tray, it stayed open); `show`
    /// still brings it forward, on a pet if one is named; anything else on
    /// stdin is let be.
    #[test]
    fn the_pets_quitting_closes_the_settings_and_show_still_comes_forward() {
        assert_eq!(asked("quit"), Some(Asked::Quit));
        assert_eq!(asked("show"), Some(Asked::Show(None)));
        assert_eq!(asked("show 7"), Some(Asked::Show(Some(7))));
        assert_eq!(asked("show seven"), Some(Asked::Show(None)));
        assert_eq!(asked(""), None);
        assert_eq!(asked("bye"), None);
    }

    /// Another pet picked, the chips of the one before stop being drawn
    /// after the picture they are on, and its own land.
    #[test]
    fn chips_of_a_page_left_are_not_drawn_to_the_end() {
        let (begin, begun) = std::sync::mpsc::channel();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let mut chips = Chips::default();
        chips.draw("fox".into(), || {
            (0..6).map(move |k| {
                let _ = begin.send(k);
                let _ = wait.recv();
                None
            })
        });
        assert_eq!(begun.recv(), Ok(0), "her first is being drawn");
        chips.draw("shiba".into(), || std::iter::repeat_n(None, 6));
        drop(go);
        assert!(begun.recv().is_err(), "her second is not begun");
        let until = Instant::now() + NEVER;
        while chips.busy() && Instant::now() < until {
            chips.take();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(chips.get("shiba").map(<[Image]>::len), Some(6));
        assert!(chips.get("fox").is_none());
    }

    /// Roger, 2026-12-03: double-clicking a name to make it 常駐 lagged,
    /// and the fox's never took. Picking a pet drew its six 眼神 chips on
    /// the window's thread (hers took 1.5 s), so the click before the
    /// double-click held the window up. Now her page opens at once, the
    /// chips arrive from another thread, and a second visit draws nothing.
    #[test]
    fn a_pets_page_opens_at_once_and_its_gaze_chips_follow() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-gaze-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(5);
        let mut pets = Pets::default();
        for (i, s) in [Species::Shiba, Species::Fox].into_iter().enumerate() {
            pets.pets
                .push(PetSave::adopt(i as u64 + 1, s, "", &mut rng));
        }
        pets.next_id = 3;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let faces = |ui: &SettingsWindow| -> Vec<u32> {
            let rows = ui.get_gazes();
            (0..slint::Model::row_count(&rows))
                .map(|i| slint::Model::row_data(&rows, i).unwrap().face.size().width)
                .collect()
        };
        let start = Instant::now();
        ui.invoke_select_pet("2".into());
        let took = start.elapsed();
        eprintln!("the fox's page took {took:?}");
        assert!(
            st.borrow().gaze_chips.busy(),
            "her chips are being drawn elsewhere"
        );
        assert!(faces(&ui).iter().all(|w| *w == 0), "shown empty meanwhile");
        // They land.
        let until = Instant::now() + NEVER;
        while st.borrow().gaze_chips.busy() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            take_chips(&ui, &mut st.borrow_mut());
        }
        let got = faces(&ui);
        assert_eq!(got.len(), 6);
        assert!(got.iter().all(|w| *w > 0), "{got:?}");
        // Back to the Shiba (its own chips start drawing) and to her
        // again: hers from the cache, at once.
        ui.invoke_select_pet("1".into());
        ui.invoke_select_pet("2".into());
        assert!(faces(&ui).iter().all(|w| *w > 0));
        // And her name's double-click makes her 常駐, as anyone's.
        ui.invoke_pin_pet("2".into());
        assert!(st.borrow().pets.pets[1].pinned, "the fox 常駐");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The preview dragged sideways turns its pet round and stays turned
    /// while held; let go, it eases back; 「轉一圈」 sets it spinning. With
    /// 「固定視角」 on, let go it stays turned, for this pet and the next.
    #[test]
    fn the_preview_turns_round_by_hand_and_by_the_button() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-turn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(7);
        for id in [1, 2] {
            pets.pets
                .push(PetSave::adopt(id, Species::Shiba, "red", &mut rng));
        }
        pets.next_id = 3;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let turn = |st: &Rc<RefCell<State>>| st.borrow().preview.as_ref().unwrap().turn;
        // Taken hold of beside the pet (the picture's corner).
        ui.invoke_preview_down(2.0, 2.0, 240.0, 220.0);
        ui.invoke_preview_moved(22.0, 3.0);
        ui.invoke_preview_moved(42.0, 4.0);
        assert_eq!(turn(&st).deg(), 40.0 * crate::turn::DEG_PER_PX);
        ui.invoke_preview_up();
        let mut t = turn(&st);
        assert!(t.moving(), "easing back");
        t.step(3.0);
        assert!(!t.moving());
        ui.invoke_spin_round();
        assert!(turn(&st).moving(), "spinning");
        // 「固定視角」: let go, it stays turned.
        ui.invoke_view_fixed_toggled(true);
        ui.invoke_preview_down(2.0, 2.0, 240.0, 220.0);
        ui.invoke_preview_moved(62.0, 2.0);
        ui.invoke_preview_up();
        let mut t = turn(&st);
        let at = t.deg();
        assert!(at != 0.0 && !t.moving(), "stays at {at}");
        t.step(3.0);
        assert_eq!(t.deg(), at);
        // The next pet's preview is seen from there too.
        ui.invoke_select_pet("2".into());
        assert_eq!(st.borrow().preview.as_ref().unwrap().pet, 2);
        assert_eq!(turn(&st).deg(), at);
        assert!(turn(&st).fixed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Pressed on the pet, the preview's pet is poked there (it squishes in
    /// and, let go, has been touched); pressed on it and dragged sideways,
    /// it turns round instead, unpoked.
    /// 「試試看」's 摸摸 (Roger's forty-second pass): two taps on the
    /// preview's head pat it (your hand comes), a hand on it rubs it and
    /// never turns it; with 摸摸 and 握手・抱抱 off the mouse's taps do
    /// nothing, but the tab's buttons still show what they do: a pat, a
    /// 搖搖抱 that holds it.
    #[test]
    fn the_playroom_pet_is_touched_as_on_the_desktop() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-pet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(9);
        pets.pets
            .push(PetSave::adopt(1, Species::Shiba, "red", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let size = (300.0, 270.0);
        let draw = |st: &Rc<RefCell<State>>| {
            let mut st = st.borrow_mut();
            let pv = st.preview.as_mut().unwrap();
            for _ in 0..3 {
                pv.anim.step(0.1);
                let params = pv.anim.params();
                pv.renderer.render(&params, Expression::Neutral);
                pv.renderer.finish();
            }
        };
        // Its head found on its picture, and on the widget.
        let head = |st: &Rc<RefCell<State>>| {
            let st = st.borrow();
            let pv = st.preview.as_ref().unwrap();
            let pic = pv.renderer.size();
            let at = petting::zone_point(&pv.renderer, Zone::Head)?;
            Some(box_point(pic, at, size))
        };
        let hand = |st: &Rc<RefCell<State>>| {
            let st = st.borrow();
            let pv = st.preview.as_ref().unwrap();
            pv.petting.as_ref().unwrap().hand()
        };
        // Its frames stepped on (a button's taps are timed by the wall).
        let step = |st: &Rc<RefCell<State>>| {
            let mut st = st.borrow_mut();
            let pv = st.preview.as_mut().unwrap();
            let petting = pv.petting.as_mut().unwrap();
            petting.step(0.05, &mut pv.anim, &mut pv.renderer, 1.0);
            pv.anim.step(0.05);
        };
        let wait_for = |st: &Rc<RefCell<State>>, want: &str| {
            let until = Instant::now() + Duration::from_secs(5);
            while hand(st) != Some(want) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(30));
                step(st);
            }
            hand(st)
        };
        ui.invoke_playroom_open();
        draw(&st);
        let Some(at) = head(&st) else {
            eprintln!("skipped: nothing drawn to hit");
            return;
        };
        for _ in 0..2 {
            ui.invoke_preview_down(at.0, at.1, size.0, size.1);
            ui.invoke_preview_up();
        }
        assert_eq!(hand(&st), Some("pat"), "two taps on its head pat it");
        // Rubbed about on it: never turned.
        ui.invoke_preview_down(at.0, at.1, size.0, size.1);
        ui.invoke_preview_moved(at.0 + 30.0, at.1 + 4.0);
        {
            let st = st.borrow();
            let pv = st.preview.as_ref().unwrap();
            assert!(pv.grab.unwrap().poke.is_some(), "still a hand on it");
            assert!(!pv.turn.moving(), "not turned");
        }
        ui.invoke_preview_up();
        // 摸摸 and 握手・抱抱 off for everyone: the mouse's taps on its head
        // do nothing; the buttons still pat it and hug it.
        {
            let mut st = st.borrow_mut();
            st.settings.touch_off.set(Touch::Stroke, false);
            st.settings.touch_off.set(Touch::PawHug, false);
        }
        ui.invoke_playroom_close();
        ui.invoke_playroom_open();
        draw(&st);
        for _ in 0..2 {
            ui.invoke_preview_down(at.0, at.1, size.0, size.1);
            ui.invoke_preview_up();
        }
        assert_eq!(hand(&st), None, "switched off");
        ui.invoke_try_out("hand-pat".into());
        assert_eq!(wait_for(&st, "pat"), Some("pat"), "the button pats it");
        ui.invoke_try_out("hand-hug-cradle".into());
        assert_eq!(wait_for(&st, "hug"), Some("hug"), "the button hugs it");
        let st = st.borrow();
        let pv = st.preview.as_ref().unwrap();
        assert_eq!(pv.anim.doing(), Some(chonkgene_core::anim::Act::Hug));
        assert_eq!(ui.get_trying().as_str(), "hand-hug-cradle");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 摸摸's 按著不放 buttons, by the frames' clock (as slow as they
    /// come): 捏臉 brings both your hands to squeeze its cheeks; each, 捏臉,
    /// a spot it dislikes, the belly trap, lets go in the end.
    #[test]
    fn the_hold_buttons_squeeze_and_let_go() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(9);
        pets.pets
            .push(PetSave::adopt(1, Species::Munchkin, "orange", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        ui.invoke_playroom_open();
        let frame = |st: &Rc<RefCell<State>>| {
            let mut st = st.borrow_mut();
            let pv = st.preview.as_mut().unwrap();
            let petting = pv.petting.as_mut().unwrap();
            petting.step(0.05, &mut pv.anim, &mut pv.renderer, 1.0);
            pv.anim.step(0.05);
            let params = pv.anim.params();
            pv.renderer.render(&params, pv.anim.expression);
            pv.renderer.finish();
        };
        for _ in 0..3 {
            frame(&st);
        }
        if petting::zone_point(&st.borrow().preview.as_ref().unwrap().renderer, Zone::Cheek)
            .is_none()
        {
            eprintln!("skipped: no cheek drawn");
            return;
        }
        let holds: Vec<petting::Hand> = petting::list(Species::Munchkin, false)
            .into_iter()
            .filter(|&(g, _)| g == petting::Group::Hold)
            .map(|(_, h)| h)
            .filter(|&h| h != petting::Hand::Rub)
            .collect();
        assert!(holds.contains(&petting::Hand::Trap), "{holds:?}");
        for hand in holds {
            ui.invoke_try_out(petting::id(hand).into());
            let mut most = 0.0f32;
            let mut frames = 0;
            while frames < 200 {
                frame(&st);
                frames += 1;
                let st = st.borrow();
                let pv = st.preview.as_ref().unwrap();
                most = most.max(pv.anim.params().touch.squeeze);
                if pv.petting.as_ref().unwrap().playing().is_none() {
                    break;
                }
            }
            assert!(frames < 200, "{hand:?} let go");
            if hand == petting::Hand::Squeeze {
                assert!(most > 0.9, "squeezed: {most}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_preview_pet_can_be_poked_or_turned_from_on_it() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-poke-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(9);
        pets.pets
            .push(PetSave::adopt(1, Species::Shiba, "red", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let size = (240.0, 220.0);
        // Drawn, and the middle of the pet found on the widget.
        let spot = {
            let mut st = st.borrow_mut();
            let pv = st.preview.as_mut().unwrap();
            for _ in 0..3 {
                pv.anim.step(0.1);
                let params = pv.anim.params();
                pv.renderer.render(&params, Expression::Neutral);
                pv.renderer.finish();
            }
            let pic = pv.renderer.size();
            let at = (0.5 * pic.0 as f32, 0.6 * pic.1 as f32);
            if pv.renderer.hit(at.0, at.1).is_none() {
                eprintln!("skipped: nothing drawn to hit");
                return;
            }
            let k = (size.0 / pic.0 as f32).min(size.1 / pic.1 as f32);
            (
                at.0 * k + 0.5 * (size.0 - pic.0 as f32 * k),
                at.1 * k + 0.5 * (size.1 - pic.1 as f32 * k),
            )
        };
        let grab = |st: &Rc<RefCell<State>>| st.borrow().preview.as_ref().unwrap().grab;
        let touched = |st: &Rc<RefCell<State>>| {
            st.borrow()
                .preview
                .as_ref()
                .unwrap()
                .anim
                .params()
                .touch
                .last
                .is_some()
        };
        ui.invoke_preview_down(spot.0, spot.1, size.0, size.1);
        assert!(grab(&st).unwrap().poke.is_some(), "pressed on it");
        ui.invoke_preview_moved(spot.0 + 2.0, spot.1 + 1.0);
        assert!(
            grab(&st).unwrap().poke.is_some(),
            "a little move still pokes"
        );
        ui.invoke_preview_up();
        assert!(touched(&st), "poked");
        assert!(!st.borrow().preview.as_ref().unwrap().turn.moving());
        // Pressed on it and dragged: turned, not poked.
        st.borrow_mut().preview.as_mut().unwrap().anim.step(5.0);
        assert!(!touched(&st));
        ui.invoke_preview_down(spot.0, spot.1, size.0, size.1);
        ui.invoke_preview_moved(spot.0 + 30.0, spot.1);
        assert!(grab(&st).unwrap().poke.is_none());
        assert_eq!(
            st.borrow().preview.as_ref().unwrap().turn.deg(),
            30.0 * crate::turn::DEG_PER_PX
        );
        ui.invoke_preview_up();
        assert!(!touched(&st), "not poked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A point on the preview widget is found on the pet's picture, drawn
    /// fitted inside it and centred; beside the picture, nowhere.
    #[test]
    fn a_point_on_the_preview_lands_on_the_picture() {
        // 261 × 192 in 240 × 220: 240 / 261 the scale, the picture 176.6
        // high in the middle.
        let k = 240.0 / 261.0;
        let top = 0.5 * (220.0 - 192.0 * k);
        let (x, y) = picture_point((261, 192), (120.0, top + 96.0 * k), (240.0, 220.0)).unwrap();
        assert!(
            (x - 130.5).abs() < 1e-3 && (y - 96.0).abs() < 1e-3,
            "{x} {y}"
        );
        assert_eq!(
            picture_point((261, 192), (120.0, top - 1.0), (240.0, 220.0)),
            None
        );
        assert_eq!(picture_point((0, 0), (120.0, 110.0), (240.0, 220.0)), None);
    }

    /// 縮放檢視 (Roger's forty-first pass): zoomed about a point, that
    /// point stays put and still lands on the same spot of the picture;
    /// the box stays covered however it is moved; never past fitted or
    /// the closest.
    #[test]
    fn the_preview_zooms_about_the_mouse_and_stays_covered() {
        let size = (208.0, 220.0);
        let pic = (227, 201);
        let about = (150.0, 60.0);
        let before = picture_point(pic, View::FIT.unzoom(about), size).unwrap();
        let v = View::FIT.zoomed(ZOOM_STEP.powi(3), about, size);
        assert!((v.zoom - ZOOM_STEP.powi(3)).abs() < 1e-4);
        let after = picture_point(pic, v.unzoom(about), size).unwrap();
        assert!(
            (before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3,
            "{before:?} {after:?}"
        );
        // Moved as far as it goes each way: the box still covered.
        for d in [(-1e4, -1e4), (1e4, 1e4), (-1e4, 1e4)] {
            let m = v.panned(d, size);
            assert!(m.at.0 <= 0.0 && m.at.1 <= 0.0, "{m:?}");
            assert!(m.at.0 + size.0 * m.zoom >= size.0 - 1e-3, "{m:?}");
            assert!(m.at.1 + size.1 * m.zoom >= size.1 - 1e-3, "{m:?}");
        }
        assert_eq!(View::FIT.zoomed(0.5, about, size), View::FIT);
        assert_eq!(v.zoomed(1e6, about, size).zoom, ZOOM_MAX);
        // Back out to fitted, wherever it was zoomed: fitted.
        assert_eq!(v.zoomed(1e-6, (10.0, 200.0), size), View::FIT);
        // ＋ brings the pet's upper middle to the middle, as far as the
        // box allows.
        let mut pm = tiny_skia::Pixmap::new(pic.0, pic.1).unwrap();
        assert_eq!(pet_point(&pm), None);
        let paint = tiny_skia::Paint::default();
        let rect = tiny_skia::Rect::from_xywh(60.0, 50.0, 100.0, 120.0).unwrap();
        pm.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
        let p = pet_point(&pm).unwrap();
        assert!(
            (p.0 - 109.5).abs() < 1.0 && (p.1 - 85.7).abs() < 1.0,
            "{p:?}"
        );
        let face = box_point(pic, p, size);
        let c = View::FIT.centred(2.0, face, size);
        let shown = (c.at.0 + face.0 * c.zoom, c.at.1 + face.1 * c.zoom);
        assert!(
            (shown.0 - 104.0).abs() < 1e-3 && (shown.1 - 110.0).abs() < 1e-3,
            "{shown:?}"
        );
        let edge = View::FIT.centred(2.0, (0.0, 0.0), size);
        assert_eq!(edge.at, (0.0, 0.0));
    }

    /// Zoomed in on a GPU, the preview draws bigger (in halves, at most
    /// 3); fitted, or with sprites, as before.
    #[test]
    fn the_preview_draws_sharper_zoomed_in() {
        assert_eq!(render_scale(1.0, 1.5, true), 1.0);
        assert_eq!(render_scale(2.0, 1.0, false), 1.0);
        assert_eq!(render_scale(1.25, 1.0, true), 1.5);
        assert_eq!(render_scale(2.0, 1.25, true), 2.5);
        assert_eq!(render_scale(4.0, 2.0, true), 3.0);
    }

    /// A pet's page has its four sounds to hear (a cat's content one its
    /// purr); one picked plays (the player opened then) and the preview
    /// acts it out for a moment.
    #[test]
    fn a_pets_sounds_play_and_the_preview_acts_them_out() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-sounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(8);
        for (i, s) in [Species::RedPanda, Species::SandCat]
            .into_iter()
            .enumerate()
        {
            pets.pets
                .push(PetSave::adopt(i as u64 + 1, s, "", &mut rng));
        }
        pets.next_id = 3;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let ids = |ui: &SettingsWindow| -> Vec<String> {
            let rows = ui.get_sounds();
            (0..slint::Model::row_count(&rows))
                .map(|i| slint::Model::row_data(&rows, i).unwrap().id.to_string())
                .collect()
        };
        assert_eq!(ids(&ui), ["Voice", "Laugh", "Grumpy", "Greet"]);
        assert!(st.borrow().sounds.is_none(), "no player until asked");
        ui.invoke_sound_picked("Laugh".into());
        {
            let st = st.borrow();
            assert!(st.sounds.is_some());
            let pv = st.preview.as_ref().unwrap();
            assert_eq!(pv.anim.expression, Expression::Giggle);
            assert!(pv.acting.is_some());
        }
        ui.invoke_select_pet("2".into());
        assert_eq!(ids(&ui)[3], "Purr", "the sand cat purrs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The owl's colour rows follow its 「造型」 (Roger's forty-second
    /// pass, item 5: 「一樣可以調整顏色」): none in its usual look, the
    /// monocle's frame in 戴單片眼鏡, the frame, mortarboard, tassel and bow
    /// tie as a scholar, with no hint under them (the fox's is about her
    /// magic); a preset picked shows on its row and is saved, and stays
    /// when the owl changes back.
    #[test]
    fn the_owls_colour_rows_follow_what_it_wears() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-owl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(9);
        pets.pets
            .push(PetSave::adopt(1, Species::Owl, "snowy", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let rows = |ui: &SettingsWindow| slint::Model::row_count(&ui.get_paint_rows());
        assert_eq!(rows(&ui), 0, "its usual look wears nothing");
        ui.invoke_form_picked("monocle".into());
        assert_eq!(st.borrow().paint, [Row::Monocle]);
        ui.invoke_form_picked("scholar".into());
        assert_eq!(st.borrow().paint, Row::WORN);
        assert_eq!(rows(&ui), 4);
        assert!(ui.get_paint_hint().is_empty());
        let row = |ui: &SettingsWindow, i: usize| {
            slint::Model::row_data(&ui.get_paint_rows(), i).unwrap()
        };
        let tie = row(&ui, 3);
        let first = slint::Model::row_data(&tie.dots, 0).unwrap();
        assert_eq!(first.id, "");
        assert_eq!(tie.now_main, first.main, "預設 at first");
        let navy = (0..slint::Model::row_count(&tie.dots))
            .map(|k| slint::Model::row_data(&tie.dots, k).unwrap())
            .find(|d| d.id == "navy")
            .unwrap();
        ui.invoke_paint_toggle(3);
        ui.invoke_paint_picked(3, "navy".into());
        assert_eq!(row(&ui, 3).now_main, navy.main);
        assert_eq!(st.borrow().pet().unwrap().bow_tie, "navy");
        ui.invoke_form_picked("chubby".into());
        assert_eq!(rows(&ui), 0);
        assert_eq!(st.borrow().pet().unwrap().bow_tie, "navy", "kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fox's colour rows open folded; a tap opens one (the one open
    /// before folds, its picker closed), a second tap folds it; folded, a
    /// row shows what is picked (its dot's colour and name; checked by the
    /// colour: the language is the whole program's, and tests running
    /// alongside change it).
    #[test]
    fn the_foxs_colour_rows_fold_and_open_one_at_a_time() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-fold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut pets = Pets::default();
        let mut rng = fastrand::Rng::with_seed(9);
        pets.pets
            .push(PetSave::adopt(1, Species::Fox, "white", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (_st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let row = |ui: &SettingsWindow, i: usize| {
            slint::Model::row_data(&ui.get_paint_rows(), i).unwrap()
        };
        assert!(slint::Model::row_count(&ui.get_paint_rows()) >= 4);
        assert_eq!(ui.get_paint_unfolded(), -1, "all folded at first");
        let first = |r: &PaintRow| slint::Model::row_data(&r.dots, 0).unwrap();
        let r0 = row(&ui, 0);
        assert_eq!(
            (r0.now_main, r0.now_light),
            (first(&r0).main, first(&r0).light)
        );
        assert!(!r0.now_label.is_empty());
        ui.invoke_paint_toggle(0);
        assert_eq!(ui.get_paint_unfolded(), 0);
        ui.invoke_paint_toggle(2);
        assert_eq!(ui.get_paint_unfolded(), 2, "one open at a time");
        ui.invoke_paint_own(2);
        assert_eq!(ui.get_paint_open(), 2, "her own colour's picker");
        let r2 = row(&ui, 2);
        assert_eq!((r2.now_main, r2.now_light), (r2.own, r2.own_light), "自訂");
        ui.invoke_paint_toggle(1);
        assert_eq!(
            (ui.get_paint_unfolded(), ui.get_paint_open()),
            (1, -1),
            "the picker went with its row"
        );
        let gold = row(&ui, 1).dots;
        let gold = (0..slint::Model::row_count(&gold))
            .map(|k| slint::Model::row_data(&gold, k).unwrap())
            .find(|d| d.id == "gold")
            .unwrap();
        ui.invoke_paint_picked(1, "gold".into());
        assert_eq!(row(&ui, 1).now_main, gold.main);
        assert_eq!(ui.get_paint_unfolded(), 1, "still open after a pick");
        ui.invoke_paint_toggle(1);
        assert_eq!(ui.get_paint_unfolded(), -1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fox's 「人型造型」 (Roger, 2026-12-23: 「供使用者選」): her usual
    /// one until another is picked, saved at once; 髮型 shows the hairdo
    /// that look has when none was picked, keeps the one that was, and
    /// goes under a hood.
    #[test]
    fn the_foxs_human_look_is_picked_and_her_hairdo_follows() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(6);
        let pets = Pets {
            pets: vec![PetSave::adopt(1, Species::Fox, "snow", &mut rng)],
            next_id: 2,
            ..Pets::default()
        };
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let saved = || {
            let st = st.borrow();
            let p = &st.pets.pets[0];
            (p.human_look(), p.hairdo.clone())
        };
        assert_eq!(saved(), (HumanLook::Usual, String::new()));
        let shown = || HAIRDOS[ui.get_hairdo() as usize];
        for (id, look, hairdo) in [
            ("sheet", HumanLook::Sheet, Some("loose")),
            ("hood", HumanLook::Hood, None),
            ("round", HumanLook::Round, Some("ponytail")),
        ] {
            ui.invoke_human_look_picked(id.into());
            assert_eq!(saved(), (look, String::new()));
            assert_eq!(ui.get_human_look(), id);
            assert_eq!(ui.get_has_hairdo(), hairdo.is_some());
            assert!(hairdo.is_none_or(|h| h == shown()), "{id}: {}", shown());
        }
        ui.invoke_hairdo_picked(2);
        ui.invoke_human_look_picked("sheet".into());
        assert_eq!(saved(), (HumanLook::Sheet, "princess".to_string()));
        assert_eq!(shown(), "princess");
        for look in HumanLook::ALL {
            assert!(!human_look_label(look).is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A red panda's page has the 「造型」 row, 原畫 (its default) picked,
    /// each chip a picture of it once drawn (on another thread); 肉肉
    /// picked is saved at once and the preview made in it. A Shiba, with
    /// one look, has no row.
    #[test]
    fn a_red_panda_picks_its_look_and_a_shiba_has_none() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-form-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(6);
        let mut pets = Pets::default();
        for (i, (s, coat)) in [(Species::Shiba, "red"), (Species::RedPanda, "pale")]
            .into_iter()
            .enumerate()
        {
            pets.pets
                .push(PetSave::adopt(i as u64 + 1, s, coat, &mut rng));
        }
        pets.next_id = 3;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        let rows = |ui: &SettingsWindow| -> Vec<(String, u32)> {
            let rows = ui.get_forms();
            (0..slint::Model::row_count(&rows))
                .map(|i| {
                    let r = slint::Model::row_data(&rows, i).unwrap();
                    (r.id.to_string(), r.picture.size().width)
                })
                .collect()
        };
        assert!(rows(&ui).is_empty(), "the Shiba has one look");
        ui.invoke_select_pet("2".into());
        assert_eq!(ui.get_form(), "sheet");
        let ids: Vec<String> = rows(&ui).into_iter().map(|r| r.0).collect();
        assert_eq!(ids, ["sheet", "chubby"]);
        let until = Instant::now() + NEVER;
        while st.borrow().form_chips.busy() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            take_chips(&ui, &mut st.borrow_mut());
        }
        assert!(rows(&ui).iter().all(|r| r.1 > 0), "{:?}", rows(&ui));
        assert_eq!(st.borrow().preview.as_ref().unwrap().form, Form::Sheet);
        ui.invoke_form_picked("chubby".into());
        {
            let st = st.borrow();
            assert_eq!(st.pets.pets[1].form, "chubby");
            assert!(st.pet_dirty, "sent to the pets");
            let pv = st.preview.as_ref().unwrap();
            assert_eq!((pv.pet, pv.form), (2, Form::Chubby));
        }
        assert_eq!(ui.get_form(), "chubby");
        // Its chips stay drawn: they do not depend on the form picked.
        assert!(rows(&ui).iter().all(|r| r.1 > 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Roger, 2026-11-19: names are dragged between 「出場中」 and
    /// 「在寵物窩休息」, a double-click makes one 常駐. Real pointer events
    /// on the window: the eighth pet, resting, dropped on the left half of
    /// the second name out goes before it, and the last one out rests in
    /// its place; a double-click on the first name pins it.
    #[test]
    fn dragging_names_moves_pets_and_a_double_click_pins() {
        use slint::LogicalPosition;
        use slint::platform::{PointerEventButton, WindowEvent};
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(slint::PhysicalSize::new(880, 620));
        let dir = std::env::temp_dir().join(format!("chonkgene-drag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(4);
        let mut pets = Pets::default();
        for (i, s) in [
            Species::Shiba,
            Species::Fold,
            Species::Duck,
            Species::Munchkin,
            Species::Owl,
            Species::Chick,
            Species::Fox,
            Species::Shiba,
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = PetSave::adopt(i as u64 + 1, s, "", &mut rng);
            p.on_desktop = i < 7;
            pets.pets.push(p);
        }
        pets.next_id = 9;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        // In Chinese, so the names sit where the screenshots show them.
        ui.invoke_language_picked(1);
        ui.show().unwrap();
        let draw = || {
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            let mut buf = vec![slint::Rgb8Pixel::default(); 880 * 620];
            window.draw_if_needed(|r| {
                r.render(&mut buf, 880);
            });
        };
        // Twice: names changed in place (the language) settle in the
        // layout on the second frame, and the pointer finds them there.
        draw();
        draw();
        // The pet process is not running here: once the first send fails,
        // the notice saying so shows on top and moves the names down (as
        // in the screenshots, where the positions below were taken). It
        // used to depend on how fast the test ran whether it was there yet.
        pass(SEND_EVERY * 2);
        draw();
        draw();
        assert!(!ui.get_notice().is_empty());
        let at = |x: f32, y: f32| LogicalPosition::new(x, y);
        // A little time between events, as a hand gives them (a click
        // and a drag both need the clock to move on).
        let send = |e: WindowEvent| {
            pass(Duration::from_millis(20));
            slint::platform::update_timers_and_animations();
            window.dispatch_event(e);
            draw();
        };
        let left = PointerEventButton::Left;
        // The resting one's name (in 「在寵物窩休息」), to 芋圓's left half
        // (the second name in 「出場中」), in small steps.
        let (from, to) = ((285.0, 380.0), (362.0, 188.0));
        // A mouse comes over a name before it presses it.
        send(WindowEvent::PointerMoved {
            position: at(from.0, from.1),
        });
        send(WindowEvent::PointerPressed {
            position: at(from.0, from.1),
            button: left,
        });
        for k in 1..=12 {
            let u = k as f32 / 12.0;
            send(WindowEvent::PointerMoved {
                position: at(from.0 + (to.0 - from.0) * u, from.1 + (to.1 - from.1) * u),
            });
        }
        send(WindowEvent::PointerReleased {
            position: at(to.0, to.1),
            button: left,
        });
        let out: Vec<u64> = st
            .borrow()
            .pets
            .pets
            .iter()
            .filter(|p| p.on_desktop)
            .map(|p| p.id)
            .collect();
        assert_eq!(
            out,
            [1, 8, 2, 3, 4, 5, 6],
            "dropped before 芋圓, 藻藻 rested"
        );
        assert_eq!(slint::Model::row_count(&ui.get_den_pets()), 1);
        // Saved for the pet process (not running here).
        let saved = store::load::<Pets>(&dir.join("pets.ron")).unwrap().unwrap();
        assert_eq!(saved.roster(), st.borrow().pets.roster());
        // A double-click on 阿柴's name: picked, then 常駐.
        let first = at(285.0, 188.0);
        send(WindowEvent::PointerMoved { position: first });
        for _ in 0..2 {
            send(WindowEvent::PointerPressed {
                position: first,
                button: left,
            });
            send(WindowEvent::PointerReleased {
                position: first,
                button: left,
            });
        }
        assert_eq!(st.borrow().selected, Some(1), "picked by the click");
        assert!(st.borrow().pets.pets[0].pinned, "pinned by a double-click");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Roger, 2026-11-19: the name boxes took more than fits and finishing
    /// an entry was unclear. Typed on the window: no more than 12 go into
    /// the name, Enter stores it; a box emptied and left with a click
    /// elsewhere is put back; Esc drops what was typed.
    #[test]
    fn a_name_is_stored_when_typing_ends_and_kept_short() {
        use slint::LogicalPosition;
        use slint::platform::{Key, PointerEventButton, WindowEvent};
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(slint::PhysicalSize::new(880, 620));
        let dir = std::env::temp_dir().join(format!("chonkgene-typing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(4);
        let mut pets = Pets::default();
        pets.pets
            .push(PetSave::adopt(1, Species::Shiba, "", &mut rng));
        pets.next_id = 2;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        ui.invoke_language_picked(1);
        // No pet process here: the note saying so is on top from the
        // start (it comes with the first thing stored), so nothing moves.
        st.borrow_mut().reachable = false;
        ui.show().unwrap();
        let draw = || {
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            let mut buf = vec![slint::Rgb8Pixel::default(); 880 * 620];
            window.draw_if_needed(|r| {
                r.render(&mut buf, 880);
            });
        };
        pass(SEND_EVERY * 2);
        draw();
        draw();
        assert!(!ui.get_notice().is_empty());
        let send = |e: WindowEvent| {
            pass(Duration::from_millis(20));
            slint::platform::update_timers_and_animations();
            window.dispatch_event(e);
            draw();
        };
        let click = |x: f32, y: f32| {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            send(WindowEvent::PointerMoved { position });
            send(WindowEvent::PointerPressed { position, button });
            send(WindowEvent::PointerReleased { position, button });
        };
        let key = |text: SharedString| {
            send(WindowEvent::KeyPressed { text: text.clone() });
            send(WindowEvent::KeyReleased { text });
        };
        // The boxes' places on this page (one pet, the note on top): under
        // 「名字」 and 「牠怎麼叫你」, beside the pet's picture.
        let field = |name: &str| match name {
            "name" => (564.0, 402.0),
            _ => (736.0, 402.0),
        };
        let (x, y) = field("name");
        click(x, y);
        key(Key::End.into());
        for _ in 0..4 {
            key(Key::Backspace.into());
        }
        for ch in "一二三四五六七八九十甲乙丙".chars() {
            key(ch.to_string().into());
        }
        assert_eq!(
            ui.get_pet_name().chars().count(),
            12,
            "{}",
            ui.get_pet_name()
        );
        assert_eq!(
            st.borrow().pets.pets[0].name,
            "阿柴",
            "not stored while typing"
        );
        key(Key::Return.into());
        assert_eq!(st.borrow().pets.pets[0].name, "一二三四五六七八九十甲乙");
        // 「牠怎麼叫你」 emptied, then a click on the page's title: put back.
        let (x, y) = field("you");
        click(x, y);
        key(Key::End.into());
        for _ in 0..4 {
            key(Key::Backspace.into());
        }
        assert_eq!(ui.get_pet_you(), "");
        click(480.0, 93.0);
        assert_eq!(ui.get_pet_you(), "主人");
        assert_eq!(st.borrow().pets.pets[0].you, "主人");
        // Typing, then Esc: dropped, the stored name back.
        let (x, y) = field("name");
        click(x, y);
        key("丁".into());
        key(Key::Escape.into());
        assert_eq!(ui.get_pet_name(), "一二三四五六七八九十甲乙");
        assert_eq!(st.borrow().pets.pets[0].name, "一二三四五六七八九十甲乙");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 「大家怎麼叫你」 (Roger, 2026-11-25): set, a pet nobody told
    /// otherwise follows it (its box empty, the shared name greyed behind
    /// it); its own typed in still wins, even its species' default; emptied
    /// or typed as the shared one, it follows again; unset, each its own.
    #[test]
    fn one_name_for_everyone_and_a_pets_own_still_wins() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-everyone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(5);
        let mut pets = Pets::default();
        pets.pets
            .push(PetSave::adopt(1, Species::Shiba, "", &mut rng));
        pets.pets
            .push(PetSave::adopt(2, Species::Owl, "", &mut rng));
        pets.next_id = 3;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        ui.invoke_language_picked(1);
        st.borrow_mut().reachable = false;
        let shiba = |st: &Rc<RefCell<State>>| st.borrow().pets.pets[0].clone();
        assert_eq!(ui.get_pet_you(), "主人");
        assert_eq!(ui.get_everyone_you(), "");

        assert_eq!(ui.invoke_everyone_you_committed("  Roger ".into()), "Roger");
        assert_eq!(st.borrow().settings.you, "Roger");
        assert_eq!(ui.get_pet_you(), "", "following: the box is empty");

        assert_eq!(ui.invoke_you_committed("主人".into()), "主人");
        assert!(shiba(&st).own_you);
        assert_eq!(shiba(&st).calls_you("Roger"), "主人");

        assert_eq!(ui.invoke_you_committed("".into()), "");
        assert_eq!(shiba(&st).calls_you("Roger"), "Roger");
        ui.invoke_you_committed("老爸".into());
        assert_eq!(ui.invoke_you_committed("Roger".into()), "");
        assert!(shiba(&st).you_untouched(), "typed as the shared one");

        ui.invoke_everyone_you_committed("".into());
        assert_eq!(ui.get_pet_you(), "主人");
        assert_eq!(shiba(&st).calls_you(""), "主人");

        // Left while typing (another page): stored as it stands.
        ui.set_everyone_you("一二三四五六七八九".into());
        ui.invoke_commit_fields();
        assert_eq!(st.borrow().settings.you, "一二三四五六七八");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Roger's twenty-seventh pass, item 2: 「動作要點幾下」, two taps by
    /// default; one sticks; a value from a hand-edited file is kept to one
    /// or two.
    #[test]
    fn taps_are_two_by_default_and_one_can_be_picked() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-taps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data.clone(), None).unwrap();
        st.borrow_mut().reachable = false;
        assert_eq!((st.borrow().settings.taps, ui.get_taps()), (2, 1));
        ui.invoke_taps_picked(0);
        assert_eq!(st.borrow().settings.taps, 1);
        ui.invoke_taps_picked(7);
        assert_eq!(st.borrow().settings.taps, 2);
        let mut s = Settings {
            taps: 9,
            ..Settings::default()
        };
        s.sanitise();
        assert_eq!(s.taps, 2);
        s.taps = 0;
        s.sanitise();
        assert_eq!(s.taps, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bumping `repaint` redraws the whole window, even when the renderer
    /// otherwise redraws only what changed (see `repaint_when_shown`).
    #[test]
    fn a_repaint_redraws_the_whole_window() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let (w, h) = (880u32, 620u32);
        window.set_size(slint::PhysicalSize::new(w, h));
        let dir = std::env::temp_dir().join(format!("chonkgene-repaint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (_st, _timers) = setup(&ui, data, None).unwrap();
        ui.show().unwrap();
        let mut buf = vec![slint::Rgb8Pixel::default(); (w * h) as usize];
        let mut draw = || {
            let mut size = None;
            window.request_redraw();
            window.draw_if_needed(|renderer| {
                let region = renderer.render(&mut buf, w as usize);
                size = Some(region.bounding_box_size());
            });
            size.map_or((0, 0), |s| (s.width, s.height))
        };
        assert_eq!(draw(), (w, h), "the first frame is whole");
        let (rw, rh) = draw();
        assert!(rw * rh < w * h / 2, "nothing changed: {rw}×{rh}");
        ui.set_repaint(ui.get_repaint() + 1);
        assert_eq!(draw(), (w, h), "a repaint redraws everything");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Seen in the first English run of a packaged build (2026-12-24): the
    /// page was 13 px wider than the window, its right margin gone and a
    /// bar to scroll sideways at the bottom.
    #[test]
    fn no_page_is_wider_than_the_window_in_any_language() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let dir = std::env::temp_dir().join(format!("chonkgene-wide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(4);
        let mut pets = Pets::default();
        // Those with rows of their own on their page, and a plain one.
        let some = [Species::Shiba, Species::Fox, Species::Owl, Species::Rabbit];
        for (i, s) in some.into_iter().enumerate() {
            pets.pets
                .push(PetSave::adopt(i as u64 + 1, s, "", &mut rng));
        }
        pets.next_id = 5;
        store::save(&data.pets(), &pets).unwrap();
        let ui = SettingsWindow::new().unwrap();
        let (_st, _timers) = setup(&ui, data, Some(1)).unwrap();
        ui.show().unwrap();
        // As it opens. (Made narrower by hand, the page scrolls sideways.)
        window.set_size(slint::PhysicalSize::new(880, 700));
        let mut buf = vec![slint::Rgb8Pixel::default(); 880 * 700];
        let mut face = chonkgene_render::text::Face::ui();
        let (mut wide, mut cut) = (Vec::new(), Vec::new());
        for lang in 1..=3 {
            ui.invoke_language_picked(lang);
            for (tab, pet) in [(0, 1), (0, 2), (0, 3), (0, 4), (1, 1), (2, 1), (3, 1)] {
                ui.set_tab(tab);
                ui.invoke_select_pet(pet.to_string().into());
                slint::platform::update_timers_and_animations();
                // Drawn, for the page to be made at all.
                window.request_redraw();
                window.draw_if_needed(|r| {
                    r.render(&mut buf, 880);
                });
                let over = ui.get_page_overflow();
                if over > 0.5 {
                    wide.push((lang, tab, pet, over));
                }
            }
            // Every switch's word whole on its chip, three to a row beside
            // the preview (`SceneChip`: 8 px kept clear on each side).
            let room = (632.0 - 240.0 - 20.0 - 2.0 * 8.0) / 3.0 - 16.0;
            for chips in [
                ui.get_touch_chips(),
                ui.get_notice_chips(),
                ui.get_together_chips(),
                ui.get_spell_chips(),
                ui.get_scene_chips(),
                ui.get_pastime_chips(),
                ui.get_pet_reach_chips(),
            ] {
                for c in slint::Model::iter(&chips) {
                    if face.measure(&c.label, 14.0) > room {
                        cut.push(c.label.to_string());
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(wide.is_empty(), "(language, tab, pet, px): {wide:?}");
        assert!(cut.is_empty(), "cut short on their chips: {cut:?}");
    }

    /// Renders every settings tab to PNG without a display:
    /// `cargo test -p chonkgene -- --ignored settings_screenshots`
    /// writes target/screens/settings-*.png (`CHONKGENE_SHOTS=play-scenes`
    /// only those). Where there is no real GPU, with
    /// `CHONKGENE_RENDERER=gpu`: drawn from sprites, the Shiba's favourite
    /// spot does not show and `playroom-rub` waits for a joy that never
    /// comes.
    #[test]
    #[ignore = "writes screenshots; run by hand"]
    fn settings_screenshots() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let (w, h) = (880u32, 620u32);
        window.set_size(slint::PhysicalSize::new(w, h));

        let dir = std::env::temp_dir().join(format!("chonkgene-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = DataDir::locate(Some(dir.clone())).unwrap();
        let mut rng = fastrand::Rng::with_seed(4);
        let mut pets = Pets::default();
        for (i, (s, coat)) in [
            (Species::Shiba, "red"),
            (Species::Fold, "bluegrey"),
            (Species::Duck, "white"),
            (Species::Munchkin, "orange"),
            (Species::Owl, "brown"),
            (Species::Chick, "yellow"),
            (Species::Fox, "white"),
            // An eighth, resting in 寵物窩: one more than the desktop
            // holds, so 「一直待在桌面上」 shows.
            (Species::Shiba, "black"),
            // A ninth, resting too: the red panda, for its 「造型」 row.
            (Species::RedPanda, "maple"),
            // A tenth, resting: the rabbit, for its 萌版 (Roger's
            // thirty-seventh pass) in its 「造型」 row.
            (Species::Rabbit, "white"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = PetSave::adopt(i as u64 + 1, s, coat, &mut rng);
            p.level = 3;
            p.xp = 60;
            p.on_desktop = i < 7;
            pets.pets.push(p);
        }
        pets.next_id = 11;
        store::save(&data.pets(), &pets).unwrap();

        let ui = SettingsWindow::new().unwrap();
        let (st, _timers) = setup(&ui, data, Some(1)).unwrap();
        ui.show().unwrap();
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        std::fs::create_dir_all(&out).unwrap();
        // Each tab in Chinese, then in Japanese and English (the choice in
        // 一般, as a user would make it: 1 繁體中文, 2 日本語, 3 English).
        let shots = [
            ("pets", 0, false),
            ("adopt", 0, true),
            ("adopt-fox", 0, true),
            // The 曼赤肯's five coats and the fox's four, also in the
            // narrowest window (two rows there): inside the card (Roger's
            // thirty-fifth pass).
            ("adopt-munchkin", 0, true),
            ("adopt-munchkin-narrow", 0, true),
            ("adopt-fox-narrow", 0, true),
            // Adopting one more fox: asked once (Roger's thirty-third and
            // fortieth passes).
            ("adopt-twin", 0, true),
            // Several at once (Roger's forty-third pass, item 1): three
            // picked, also in the narrowest window; asked once for the two
            // already at home; 「全部都要」.
            ("adopt-several", 0, true),
            ("adopt-several-narrow", 0, true),
            ("adopt-several-twins", 0, true),
            ("adopt-all", 0, true),
            ("play", 1, false),
            ("quiet", 2, false),
            ("general", 3, false),
            // The fox's card, tall enough to show her human form's choices
            // (only where she can take it: run with CHONKGENE_RENDERER=gpu
            // on a software GPU).
            ("pets-fox", 0, false),
            // 「大家怎麼叫你」 set: the box in 一般, and the Shiba's own
            // box empty with the shared name greyed behind it.
            ("general-you", 3, false),
            ("pets-you", 0, false),
            // The duckling's card down to its 眼神 row (dot eyes, its own
            // gaze 厭世).
            ("pets-gaze", 0, false),
            // The red panda's card down to its 「造型」 row (原畫 picked).
            ("pets-form", 0, false),
            // The rabbit's, its 戴帽子 picked (all three of its forms).
            ("pets-hood", 0, false),
            // The owl's, its 學者版 picked (Roger's forty-second pass, item
            // 5): the colour rows of what it wears, the bow tie's opened.
            ("pets-scholar", 0, false),
            // The fox's colour rows, one opened with its picker (her own
            // colour being made); the rest folded.
            ("pets-fox-open", 0, false),
            // 互動與聲音 down to 「場景」, two of them turned off.
            ("play-scenes", 1, false),
            // Roger's forty-first pass: 互動與聲音 with some switches off
            // for everyone (抓起來, 吵架, 天雷), down to 「像人一樣」 (the
            // forty-second, item 6), and the fox's page down to her own (戳戳 off for her; those off for everyone
            // outlined), her preview zoomed in on.
            ("play-switches", 1, false),
            ("pets-switches", 0, false),
            // Roger's forty-second pass: 「試試看」 opened over the window,
            // the fox's, 施展法術 being played; the Shiba's, 啃骨頭; the
            // fox's sounds; the fox's in the smallest window; 摸摸, the
            // Shiba's head patted, the fox held in a 環抱, the 折耳貓's
            // cheeks squeezed, the Shiba rubbed to its peak of joy; the
            // Shiba singed by her 狐火, sooty, its eyes white, coughing.
            ("playroom", 0, false),
            ("playroom-shiba", 0, false),
            ("playroom-sounds", 0, false),
            ("playroom-narrow", 0, false),
            ("playroom-touch", 0, false),
            ("playroom-hug", 0, false),
            ("playroom-squeeze", 0, false),
            ("playroom-rub", 0, false),
            ("playroom-singed", 0, false),
            // Roger's forty-second pass, item 6: the owl reading its book
            // (「像人一樣」), its pages open, a few seconds in.
            ("playroom-owl", 0, false),
            // The duckling bottom up on its small pond.
            ("playroom-dabble", 0, false),
        ];
        // Only those whose name starts so, for a look at one page.
        let only = std::env::var("CHONKGENE_SHOTS").ok();
        for (lang, pick, (name, tab, adopting)) in [("", 1, ()), ("-ja", 2, ()), ("-en", 3, ())]
            .into_iter()
            .flat_map(|(l, p, ())| shots.into_iter().map(move |s| (l, p, s)))
        {
            if name == "pets" {
                ui.invoke_language_picked(pick);
            }
            if only.as_ref().is_some_and(|o| !name.starts_with(o.as_str())) {
                continue;
            }
            let tall = name == "pets-fox" || name == "pets-gaze";
            let (w, h) = if name == "pets-form" || name == "pets-hood" {
                (w, 1320)
            } else if name == "pets-fox-open" || name == "pets-scholar" {
                (w, 1900)
            } else if name == "play-switches" || name == "play-scenes" {
                (w, 1640)
            } else if name == "playroom-narrow" {
                (760, 560)
            } else if name == "pets-switches" {
                (w, 2700)
            } else if tall {
                (w, 1180)
            } else if name.ends_with("-narrow") {
                (760, h)
            } else {
                (w, h)
            };
            window.set_size(slint::PhysicalSize::new(w, h));
            let pet = match name {
                "pets-fox" => "7",
                "pets-gaze" => "3",
                "pets-form" => "9",
                "pets-hood" => "10",
                "pets-scholar" => "5",
                "pets-fox-open" | "pets-switches" => "7",
                "playroom" | "playroom-sounds" | "playroom-narrow" | "playroom-hug" => "7",
                "playroom-squeeze" => "2",
                "playroom-owl" => "5",
                "playroom-dabble" => "3",
                _ => "1",
            };
            ui.invoke_select_pet(pet.into());
            // Opened on the pet picked (in the window no other can be picked
            // while it is open), closed for the rest.
            if name.starts_with("playroom") {
                ui.invoke_playroom_open();
                ui.set_playroom_tab(match name {
                    "playroom-sounds" => 2,
                    "playroom-touch" | "playroom-hug" | "playroom-squeeze" | "playroom-rub" => 1,
                    _ => 0,
                });
            } else if ui.get_playroom() {
                ui.invoke_playroom_close();
            }
            if name == "pets-hood" {
                ui.invoke_form_picked("hood".into());
            }
            if name == "pets-scholar" {
                ui.invoke_form_picked("scholar".into());
                ui.invoke_paint_toggle(3);
            }
            if name == "pets-fox-open" {
                ui.invoke_paint_toggle(1);
                ui.invoke_paint_own(1);
            }
            // Its 眼神 and 「造型」 chips, drawn on another thread, in the
            // picture.
            let until = Instant::now() + Duration::from_secs(60);
            let busy = || {
                let st = st.borrow();
                st.gaze_chips.busy() || st.form_chips.busy() || st.look_chips.busy()
            };
            while busy() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
                take_chips(&ui, &mut st.borrow_mut());
            }
            ui.set_tab(tab);
            ui.set_adopting(adopting);
            let everyone = if name.ends_with("-you") { "阿傑" } else { "" };
            ui.invoke_everyone_you_committed(everyone.into());
            ui.set_everyone_you(everyone.into());
            if adopting {
                ui.invoke_start_adopting();
            }
            if name == "adopt" {
                ui.invoke_pick_adopt_species("chick".into());
            } else if name.starts_with("adopt-fox") {
                ui.invoke_pick_adopt_species("fox".into());
                ui.invoke_pick_adopt_coat("fox".into(), "night".into());
            } else if name.starts_with("adopt-munchkin") {
                ui.invoke_pick_adopt_species("munchkin".into());
            } else if name == "adopt-twin" {
                ui.invoke_pick_adopt_species("fox".into());
                ui.invoke_adopt();
            } else if name.starts_with("adopt-several") {
                // Three picked, the fox in her night coat; the Shiba and
                // the fox already at home, asked once for both.
                for id in ["chick", "fox", "shiba"] {
                    ui.invoke_pick_adopt_species(id.into());
                }
                ui.invoke_pick_adopt_coat("fox".into(), "night".into());
                if name == "adopt-several-twins" {
                    ui.invoke_adopt();
                }
            } else if name == "adopt-all" {
                ui.invoke_adopt_all();
            }
            // Two scenes off for 「play-scenes」, on again for the rest.
            for i in [0, 5] {
                let scene = Scene::OWN[i];
                let on = st.borrow().settings.scenes_off.is_on(scene);
                if on == (name == "play-scenes") {
                    ui.invoke_switch_toggled("scene".into(), scene.id().into());
                }
            }
            // Some switches off for the two switch pictures, on again for
            // the rest; the fox's own 戳戳 the same, and her preview zoomed.
            let switches = name.ends_with("-switches");
            for (group, id) in [
                ("touch", "lift"),
                ("together", "squabble"),
                ("spell", "zap"),
            ] {
                let off = {
                    let st = st.borrow();
                    let s = &st.settings;
                    let list = match group {
                        "touch" => &s.touch_off,
                        "together" => &s.together_off,
                        _ => &s.spells_off,
                    };
                    list.0.iter().any(|x| x == id)
                };
                if off != switches {
                    ui.invoke_switch_toggled(group.into(), id.into());
                }
            }
            // 法術時間 短 for everyone in the switch pictures, 普通 again for
            // the rest.
            ui.invoke_spell_time_picked(if switches { 0 } else { 1 });
            if pet == "7" {
                let off = st
                    .borrow()
                    .pet()
                    .is_some_and(|p| !p.touch_off.is_on(Touch::Poke));
                if off != switches {
                    ui.invoke_pet_switch_toggled("touch".into(), "poke".into());
                }
                // Hers: her spells pass her by, held 長 (shown, though off).
                let off = st
                    .borrow()
                    .pet()
                    .is_some_and(|p| !p.reach_off.is_on(Reach::Spells));
                if off != switches {
                    ui.invoke_pet_switch_toggled("reach".into(), "spells".into());
                }
                ui.invoke_pet_spell_time_picked(if switches { 3 } else { 0 });
                ui.invoke_preview_zoom_step(0, 208.0, 220.0);
            }
            // The preview once it can be seen (its frames are drawn on
            // other threads), and a frame drawn after that: it draws one
            // once 1/30 s has really passed since the last (wall time), so
            // with its chips already drawn (the second and third
            // languages) the picture came too soon and showed the pet
            // picked before, or nothing.
            let until = Instant::now() + Duration::from_secs(60);
            let ready = || {
                st.borrow().preview.as_ref().is_none_or(|pv| {
                    pv.renderer.ready() && pv.rescale_at.is_none() && pv.next.is_none()
                })
            };
            // Its timer runs on the test's clock, moved on with the wall's.
            let settle = || {
                while !ready() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(20));
                    pass(Duration::from_millis(20));
                    slint::platform::update_timers_and_animations();
                }
            };
            settle();
            // Zoomed in on her face once she can be seen, and drawn again
            // at the zoom's scale.
            if switches {
                ui.invoke_preview_zoom_step(3, 208.0, 220.0);
                std::thread::sleep(RESCALE_AFTER);
                settle();
            }
            // Her spell a second in, the circle round her feet (its frames
            // are timed by the wall, slow to draw here: so by its own clock);
            // the Shiba lain down to gnaw its bone; singed, past its daze
            // and second blink, coughing.
            let trying = match name {
                "playroom" | "playroom-narrow" => Some(("cast", 1.0)),
                "playroom-shiba" => Some(("scene-bone", 3.0)),
                "playroom-singed" => Some(("singed", 1.7)),
                "playroom-owl" => Some(("pastime-read", 3.0)),
                "playroom-dabble" => Some(("act-dabble", 2.6)),
                _ => None,
            };
            if let Some((id, at)) = trying {
                ui.invoke_try_out(id.into());
                let since = || {
                    let st = st.borrow();
                    let pv = st.preview.as_ref();
                    pv.and_then(|pv| pv.trying.as_ref())
                        .map(tryout::Playing::since)
                };
                while since().is_some_and(|t| t < at) && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(20));
                    pass(Duration::from_millis(20));
                    slint::platform::update_timers_and_animations();
                }
                assert!(since().is_some(), "{id} still playing");
            }
            // A hand on it from 摸摸: the Shiba being stroked (its words
            // said), the fox held round (both by the time since your hand
            // came, as it is drawn), the 折耳貓's cheeks in your hands, the
            // Shiba a second into its peak of joy.
            let hand = match name {
                "playroom-touch" => Some(("hand-pat", 2.4)),
                "playroom-hug" => Some(("hand-hug-wrap", 1.2)),
                "playroom-squeeze" => Some(("hand-squeeze", 0.0)),
                "playroom-rub" => Some(("hand-rub", 0.0)),
                _ => None,
            };
            if let Some((id, at)) = hand {
                ui.invoke_try_out(id.into());
                let ready = || {
                    let st = st.borrow();
                    let pv = st.preview.as_ref().unwrap();
                    let p = pv.petting.as_ref().unwrap();
                    match name {
                        "playroom-squeeze" => pv.anim.params().touch.squeeze >= 1.0,
                        "playroom-rub" => p.peak_secs().is_some_and(|t| t >= 1.0),
                        _ => p.hand_secs().is_some_and(|t| t >= at),
                    }
                };
                while !ready() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(20));
                    pass(Duration::from_millis(20));
                    slint::platform::update_timers_and_animations();
                }
                assert!(ready(), "{id}: not seen in time");
            }
            std::thread::sleep(Duration::from_millis(50));
            pass(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
            pass(Duration::from_millis(600));
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            let mut buf = vec![slint::Rgb8Pixel::default(); (w * h) as usize];
            window.draw_if_needed(|renderer| {
                renderer.render(&mut buf, w as usize);
            });
            let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
            let (dst, _) = pm.data_mut().as_chunks_mut::<4>();
            for (px, d) in buf.iter().zip(dst) {
                *d = [px.r, px.g, px.b, 255];
            }
            pm.save_png(out.join(format!("settings-{name}{lang}.png")))
                .unwrap();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
