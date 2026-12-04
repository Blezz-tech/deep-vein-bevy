//! Bevy UI: меню, топбар, палитра построек, панель выбора, модалки
//! (технологии/схемы/помощь), пауза, итоги, тосты, подсказки.
//! Вырос из HUD удалённой веб-оболочки (см. историю git): emit/hint/toastKind.
use bevy::prelude::*;
use bevy::text::{Font, FontSource, FontSize, TextSpan};
use bevy::ui_widgets::{observe, Activate, Button};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::{BackgroundGradient, BorderRadius, BoxShadow, ColorStop, Gradient, LinearGradient, ShadowStyle};
use deep_vein_sim::defs::*;
use serde_json::{json, Value};
use crate::{Handles, Mode, SimRes, Snap, View2, T};
use crate::render::{Fx, Upos, BCOL};

// ── геометрия раскладки (должна совпадать с over_ui ниже) ──
const TOP_H: f32 = 36.0;      // высота топбара
const BOT_H: f32 = 88.0;      // высота нижней палитры
const MINI: f32 = 180.0;      // сторона миникарты
const MINI_TOP: f32 = 42.0;   // миникарта: отступ сверху
const MINI_RIGHT: f32 = 12.0; // миникарта: отступ справа
const SEL_W: f32 = 282.0;     // панель выбора: ширина + отступ
const SEL_H: f32 = 320.0;     // панель выбора: высота запаса для кликов

const PANEL: Color = Color::srgba(0.03, 0.03, 0.05, 0.93);
const DIM_FULL: Color = Color::srgba(0.0, 0.0, 0.0, 0.72);
const BTN: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);
const BTN_BD: Color = Color::srgba(1.0, 1.0, 1.0, 0.16);
const ON_SKY: Color = Color::srgba(0.25, 0.55, 1.0, 0.30);
const ON_GRN: Color = Color::srgba(0.2, 0.8, 0.4, 0.25);
const ON_AMBER: Color = Color::srgba(1.0, 0.7, 0.2, 0.28);
const OFF: Color = Color::srgba(1.0, 1.0, 1.0, 0.03);
const INK: Color = Color::srgb(0.93, 0.93, 0.95);
const DIM: Color = Color::srgb(0.62, 0.62, 0.67);
const AMBER: Color = Color::srgb(1.0, 0.78, 0.25);
const SKY: Color = Color::srgb(0.45, 0.78, 1.0);
const GRN: Color = Color::srgb(0.35, 0.9, 0.45);
const RED: Color = Color::srgb(1.0, 0.42, 0.36);
const PURP: Color = Color::srgb(0.75, 0.55, 1.0);
const CARD_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.045);
const CARD_BD: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);
const GOLD: Color = Color::srgb(0.984, 0.749, 0.141);
const GOLD_BD: Color = Color::srgba(0.984, 0.749, 0.141, 0.55);
const DIFF_ON: Color = Color::srgba(0.984, 0.749, 0.141, 0.10);
const GRAY_TXT: Color = Color::srgb(0.61, 0.64, 0.69);
const FAINT: Color = Color::srgb(0.42, 0.43, 0.47);
const BTN_INK: Color = Color::srgb(0.137, 0.075, 0.012);
const START_L: Color = Color::srgb(0.984, 0.749, 0.141);
const START_R: Color = Color::srgb(0.918, 0.345, 0.047);

const STOCK_TOP: [usize; 11] = [5, 7, 6, 8, 9, 10, 1, 3, 4, 11, 12];
const PHASES: [&str; 4] = ["Проходка", "Разведка глубин", "Война в тенях", "Штурм Ядра"];
const FEATS: [(&str, &str); 6] = [
    ("Бурение и тьма", "Старт в замкнутой пещере. Сланец, гранит, обсидиан. Свет — оружие и уязвимость."),
    ("Единая энергосеть", "Опоры ЛЭП, пролёты, перегрузка, потери, вампиры-диверсанты."),
    ("Свободные конвейеры", "Линии сами огибают стены. Юниты ходят поверх. Линию можно перерезать."),
    ("Модульные цепочки", "Руда → слитки → сталь → шасси + орудия → танк."),
    ("Древо технологий", "3 ветки × 4 уровня. Терминал физически поглощает ресурсы."),
    ("Война в тенях", "Танки бурят туннели, кроты ставят вампиров, турели слепы без света."),
];
const DIFFS: [(&str, &str); 3] = [
    ("Рекрут", "Враг медлит и бьёт реже"),
    ("Ветеран", "Честная война по документу"),
    ("Генерал", "Первый удар на 4-й минуте"),
];

// ── тосты и зал славы ──
pub(crate) struct ToastRec { text: String, kind: u8, ttl: f32 } // kind: 0 info 1 good 2 warn 3 bad
#[derive(Resource, Default)]
pub struct Toasts(pub Vec<ToastRec>);
#[derive(Resource)]
pub struct Scores { pub list: Vec<(String, u32, bool, f32)>, pub saved: bool }
impl Default for Scores { fn default() -> Self { Scores { list: Vec::new(), saved: true } } }

pub fn toast_kind(t: &str) -> u8 {
    for k in ["Потеряно", "Прорыв", "перерезана", "выслал", "Гнездо", "Перегорел", "ударн"] {
        if t.contains(k) { return 3; }
    }
    for k in ["Обнаружено", "Исследовано", "готов", "развёрнута", "сохранена", "проложена", "уничтожен"] {
        if t.contains(k) { return 1; }
    }
    let l = t.to_lowercase();
    for k in ["нужно", "нет", "нельзя", "не хватает", "максимум", "очередь"] {
        if l.contains(k) { return 2; }
    }
    0
}
pub fn push_toast(ts: &mut Toasts, text: String) {
    if ts.0.len() >= 5 { ts.0.remove(0); }
    let kind = toast_kind(&text);
    ts.0.push(ToastRec { text, kind, ttl: 4.2 });
}

// ── кнопки: один observer on_btn на всех, диспетчер по UiBtn ──
#[derive(Component, Clone, Copy, PartialEq)]
pub enum UiBtn {
    Start, Diff(u8), MenuHelp,
    Speed, Pause, Help,
    ModeBtn(u8), TechTgl, SchemTgl, VBuild, Build(i32),
    Produce(u8), Stop, Lights, Dig, Droids, Army,
    Research(u8, u8), SchemSave, SchemPlace(usize), SchemDel(usize),
    Resume, Restart, ToMenu, Revenge, Fame,
    Base, Zin, Zout, OkBtn,
}

// ── enum-маркеры текстов и корней: в каждой системе только один мутабельный
// запрос на Text/Visibility (иначе Bevy паникует B0001), сущности различаем кодом.
#[derive(Component, Clone, Copy)]
pub enum Txt {
    Top, Speed, Build(i32),
    SelTitle, SelDesc, SelBuf, SelAux, Prod(u8),
    Hint, Warn, Toast(usize),
    Prog, TechReq(u8, u8), Res(u8),
    Over, OScores, MScores, DiffT(u8),
}
#[derive(Component, Clone, Copy)]
pub enum Vis { SelBox, WarnBox, Top, Bot, HintBox, Mini, Tech, Schem, Help, Pause, Over, Menu, ToastV(usize) }
#[derive(Component)] pub(crate) struct TechBox { b: u8, l: u8 }
#[derive(Component)] pub(crate) struct SchemList;
#[derive(Component)] pub(crate) struct SchemRow;


fn short_name(name: &str) -> String {
    let w = name.split(' ').next().unwrap_or(name);
    if w.chars().count() > 11 { format!("{}…", w.chars().take(10).collect::<String>()) } else { w.to_string() }
}
fn tf(font: &Handle<Font>, s: String, size: f32) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont { font: FontSource::Handle(font.clone()), font_size: FontSize::Px(size), ..default() }, TextColor(INK))
}
fn spawn_btn(c: &mut Commands, parent: Entity, id: UiBtn, label: &str, size: f32, w: f32, h: f32, font: &Handle<Font>) {
    let (tx, tfo, tc) = tf(font, label.to_string(), size);
    c.entity(parent).with_children(|p| {
        p.spawn((Button, id,
            Node { width: Val::Px(w), height: Val::Px(h), justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0,
                overflow: Overflow::clip(), ..default() },
            BackgroundColor(BTN), BorderColor::all(BTN_BD), observe(on_btn)))
            .with_children(|q| { q.spawn((tx, tfo, tc)); });
    });
}

// ── процедурная графика меню (вместо CSS веб-оригинала) ──
struct Pix { w: i32, h: i32, d: Vec<u8> }
impl Pix {
    fn new(w: i32, h: i32) -> Pix { Pix { w, h, d: vec![0u8; (w * h) as usize * 4] } }
    fn set(&mut self, x: i32, y: i32, c: (u8, u8, u8, u8)) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return; }
        let o = ((y * self.w + x) as usize) * 4;
        self.d[o] = c.0; self.d[o + 1] = c.1; self.d[o + 2] = c.2; self.d[o + 3] = c.3;
    }
    fn hline(&mut self, x0: i32, x1: i32, y: i32, c: (u8, u8, u8, u8)) {
        for x in x0.min(x1)..=x0.max(x1) { self.set(x, y, c); }
    }
    fn vline(&mut self, x: i32, y0: i32, y1: i32, c: (u8, u8, u8, u8)) {
        for y in y0.min(y1)..=y0.max(y1) { self.set(x, y, c); }
    }
    fn seg(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: (u8, u8, u8, u8)) {
        let (mut x, mut y) = (x0, y0);
        let (dx, dy) = ((x1 - x0).abs(), -((y1 - y0).abs()));
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            self.set(x, y, c);
            if x == x1 && y == y1 { break; }
            let e2 = 2 * err;
            if e2 >= dy { err += dy; x += sx; }
            if e2 <= dx { err += dx; y += sy; }
        }
    }
    fn circle(&mut self, cx: i32, cy: i32, r: i32, c: (u8, u8, u8, u8)) {
        let mut a = 0.0f32;
        while a < 6.2832 {
            self.set(cx + (a.cos() * r as f32) as i32, cy + (a.sin() * r as f32) as i32, c);
            a += 0.05;
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: (u8, u8, u8, u8)) {
        self.hline(x0, x1, y0, c); self.hline(x0, x1, y1, c);
        self.vline(x0, y0, y1, c); self.vline(x1, y0, y1, c);
    }
}

struct MenuArt { bg: Handle<Image>, icons: [Handle<Image>; 6], tri: Handle<Image> }

fn menu_img(images: &mut Assets<Image>, p: Pix) -> Handle<Image> {
    let mut img = Image::new(
        Extent3d { width: p.w as u32, height: p.h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2, p.d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::linear();
    images.add(img)
}

/// Фон меню 800×450: тёмная база, тёплое пятно слева-вверху, холодное
/// справа-внизу, тонкая сетка. Плюс 6 золотых иконок (в шрифте нет символов)
/// и тёмный треугольник для кнопки старта.
fn menu_art(images: &mut Assets<Image>) -> MenuArt {
    const GG: (u8, u8, u8, u8) = (251, 191, 36, 255);
    let (bw, bh) = (800i32, 450i32);
    let mut bg = Pix::new(bw, bh);
    for y in 0..bh {
        for x in 0..bw {
            let t = y as f32 / bh as f32;
            let (mut r, mut g, mut b) = (6.0 - 3.0 * t, 8.0 - 4.0 * t, 14.0 - 6.0 * t);
            let dw = (((x - 120) * (x - 120) + (y - 40) * (y - 40)) as f32).sqrt();
            let fw = (1.0 - dw / 380.0).max(0.0);
            r += 150.0 * fw * fw; g += 88.0 * fw * fw; b += 28.0 * fw * fw;
            let dc = (((x - 700) * (x - 700) + (y - 420) * (y - 420)) as f32).sqrt();
            let fc = (1.0 - dc / 430.0).max(0.0);
            r += 12.0 * fc * fc; g += 66.0 * fc * fc; b += 78.0 * fc * fc;
            if x % 16 == 0 || y % 16 == 0 { r += 8.0; g += 8.0; b += 10.0; }
            if x % 80 == 0 || y % 80 == 0 { r += 6.0; g += 6.0; b += 8.0; }
            bg.set(x, y, r.min(255.0) as u8, g.min(255.0) as u8, b.min(255.0) as u8, 255);
        }
    }
    // 0 — бур: контур сверла остриём вниз.
    let mut p0 = Pix::new(30, 30);
    p0.seg(15, 4, 6, 24, GG); p0.seg(15, 4, 24, 24, GG); p0.hline(6, 24, 24, GG);
    // 1 — энергосеть: молния.
    let mut p1 = Pix::new(30, 30);
    p1.seg(17, 3, 10, 15, GG); p1.seg(10, 15, 15, 15, GG); p1.seg(15, 15, 12, 27, GG);
    p1.seg(12, 27, 21, 12, GG); p1.seg(21, 12, 15, 12, GG); p1.seg(15, 12, 17, 3, GG);
    // 2 — конвейеры: две встречные стрелки.
    let mut p2 = Pix::new(30, 30);
    p2.hline(4, 22, 10, GG); p2.seg(22, 10, 17, 7, GG); p2.seg(22, 10, 17, 13, GG);
    p2.hline(8, 26, 20, GG); p2.seg(8, 20, 13, 17, GG); p2.seg(8, 20, 13, 23, GG);
    // 3 — цепочки: два сцепленных звена.
    let mut p3 = Pix::new(30, 30);
    p3.rect(5, 5, 14, 14, GG); p3.rect(15, 15, 25, 25, GG);
    // 4 — древо: ствол с тремя ветвями и точками.
    let mut p4 = Pix::new(30, 30);
    p4.vline(15, 16, 26, GG);
    p4.seg(15, 16, 6, 6, GG); p4.seg(15, 16, 15, 6, GG); p4.seg(15, 16, 24, 6, GG);
    for (dx, dy) in [(6, 6), (15, 6), (24, 6)] {
        p4.hline(dx - 1, dx, dy, GG); p4.hline(dx - 1, dx, dy + 1, GG);
    }
    // 5 — война: прицел.
    let mut p5 = Pix::new(30, 30);
    p5.circle(15, 15, 8, GG);
    p5.hline(1, 6, 15, GG); p5.hline(23, 28, 15, GG);
    p5.vline(15, 1, 6, GG); p5.vline(15, 23, 28, GG);
    // Треугольник «старт» тёмным по прозрачному.
    let mut pt = Pix::new(18, 18);
    for y in 3..15 {
        pt.hline(5, 13 - (y - 9).abs(), y, (35, 19, 3, 255));
    }
    MenuArt {
        bg: menu_img(images, bg),
        icons: [menu_img(images, p0), menu_img(images, p1), menu_img(images, p2),
            menu_img(images, p3), menu_img(images, p4), menu_img(images, p5)],
        tri: menu_img(images, pt),
    }
}

/// Градиент заголовка LOGISTICS: amber → orange → cyan, как в вебе.
fn grad_title(t: f32) -> Color {
    let (a, b, c) = ((251.0, 191.0, 36.0), (249.0, 115.0, 22.0), (34.0, 211.0, 238.0));
    let (p, q, k) = if t < 0.5 { (a, b, t * 2.0) } else { (b, c, (t - 0.5) * 2.0) };
    Color::srgb((p.0 + (q.0 - p.0) * k) / 255.0, (p.1 + (q.1 - p.1) * k) / 255.0, (p.2 + (q.2 - p.2) * k) / 255.0)
}

fn diff_glow() -> ShadowStyle {
    ShadowStyle { color: Color::srgba(0.984, 0.749, 0.141, 0.35), x_offset: Val::Px(0.0),
        y_offset: Val::Px(0.0), spread_radius: Val::Px(2.0), blur_radius: Val::Px(16.0) }
}

fn spawn_diff(c: &mut Commands, parent: Entity, d: u8, font: &Handle<Font>) {
    // Начальный стиль под дефолт Mode.diff = 1; дальше красит ui_sel.
    let sel = d == 1;
    let (tx, tfo, _) = tf(font, DIFFS[d as usize].0.to_string(), 13.0);
    let (dx, dfo, _) = tf(font, DIFFS[d as usize].1.to_string(), 10.0);
    c.entity(parent).with_children(|p| {
        p.spawn((Button, UiBtn::Diff(d),
            Node { width: Val::Px(210.0), height: Val::Px(66.0), flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(6.0)), border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)), ..default() },
            BackgroundColor(if sel { DIFF_ON } else { CARD_BG }),
            BorderColor::all(if sel { GOLD_BD } else { CARD_BD }),
            BoxShadow(if sel { vec![diff_glow()] } else { Vec::new() }),
            observe(on_btn)))
            .with_children(|q| {
                q.spawn((tx, tfo, TextColor(if sel { GOLD } else { INK }), Txt::DiffT(d)));
                q.spawn((dx, dfo, TextColor(GRAY_TXT)));
            });
    });
}

// ── построение всего UI за один вызов из setup ──
pub fn spawn_ui(c: &mut Commands, font: Handle<Font>, mini: Handle<Image>, images: &mut Assets<Image>) {
    // Топбар: строка состояния + скорость/пауза/помощь.
    let (tx, tfo, tc) = tf(&font, String::new(), 12.0);
    let top = c.spawn((Vis::Top, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0),
        height: Val::Px(TOP_H), flex_direction: FlexDirection::Row, align_items: AlignItems::Center,
        padding: UiRect { left: Val::Px(8.0), right: Val::Px(8.0), top: Val::Px(0.0), bottom: Val::Px(0.0) }, ..default() },
        BackgroundColor(PANEL))).id();
    c.entity(top).with_children(|p| {
        p.spawn((tx, tfo, tc, Txt::Top, Node { flex_grow: 1.0, ..default() }));
    });
    let (sx, sfo, sc) = tf(&font, String::from("x1"), 12.0);
    c.entity(top).with_children(|p| {
        p.spawn((Button, UiBtn::Speed,
            Node { width: Val::Px(44.0), height: Val::Px(26.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0, ..default() },
            BackgroundColor(BTN), BorderColor::all(BTN_BD), observe(on_btn)))
            .with_children(|q| { q.spawn((sx, sfo, sc, Txt::Speed)); });
    });
    spawn_btn(c, top, UiBtn::Pause, "II", 12.0, 44.0, 26.0, &font);
    spawn_btn(c, top, UiBtn::Help, "?", 12.0, 44.0, 26.0, &font);

    // Нижняя палитра: режимы + ЛЭП + постройки.
    let bot = c.spawn((Vis::Bot, Node { position_type: PositionType::Absolute, bottom: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0),
        height: Val::Px(BOT_H), flex_direction: FlexDirection::Row, align_items: AlignItems::Center,
        padding: UiRect { left: Val::Px(6.0), right: Val::Px(6.0), top: Val::Px(0.0), bottom: Val::Px(0.0) }, ..default() },
        BackgroundColor(PANEL))).id();
    spawn_btn(c, bot, UiBtn::ModeBtn(1), "БУР\n[B]", 10.0, 70.0, 76.0, &font);
    spawn_btn(c, bot, UiBtn::ModeBtn(2), "ЛОГИ\n[C]", 10.0, 70.0, 76.0, &font);
    spawn_btn(c, bot, UiBtn::TechTgl, "ТЕХН\n[T]", 10.0, 70.0, 76.0, &font);
    spawn_btn(c, bot, UiBtn::SchemTgl, "СХЕМ\n[E]", 10.0, 70.0, 76.0, &font);
    spawn_btn(c, bot, UiBtn::VBuild, "ЛЭП\n[V]", 10.0, 70.0, 76.0, &font);
    for k in 0..B_COUNT {
        let d = &BDEFS[k];
        if !d.buildable { continue; }
        let cost = if d.cost.is_empty() { String::from("\u{2014}") } else { d.cost.iter().map(|(_, n)| n.to_string()).collect::<Vec<_>>().join("\u{b7}") };
        let short = short_name(d.name);
        let (lx, lfo, lc) = tf(&font, format!("[{}]\n{}\n{}", d.key.to_uppercase(), short, cost), 9.0);
        c.entity(bot).with_children(|p| {
            p.spawn((Button, UiBtn::Build(k as i32),
                Node { width: Val::Px(66.0), height: Val::Px(76.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0,
                    overflow: Overflow::clip(), ..default() },
                BackgroundColor(BTN), BorderColor::all(BTN_BD), observe(on_btn)))
                .with_children(|q| { q.spawn((lx, lfo, lc, Txt::Build(k as i32))); });
        });
    }

    // Панель выбора (справа над палитрой): здание / юниты / логистика.
    let sel = c.spawn((Vis::SelBox, Node { position_type: PositionType::Absolute, right: Val::Px(12.0), bottom: Val::Px(BOT_H + 8.0),
        width: Val::Px(SEL_W - 12.0), flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(8.0)), ..default() },
        BackgroundColor(PANEL), Visibility::Hidden)).id();
    c.entity(sel).with_children(|p| {
        let (a, b, cc) = tf(&font, String::new(), 13.0); p.spawn((a, b, cc, Txt::SelTitle));
        let (a, b, cc) = tf(&font, String::new(), 10.0); p.spawn((a, b, cc, Txt::SelDesc));
        let (a, b, cc) = tf(&font, String::new(), 10.0); p.spawn((a, b, cc, Txt::SelBuf));
        let (a, b, cc) = tf(&font, String::new(), 10.0); p.spawn((a, b, cc, Txt::SelAux));
    });
    let prod_row = c.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, ..default() }).id();
    c.entity(sel).add_child(prod_row);
    for u in [0u8, 1, 2, 3, 4] {
        let d = &UDEFS[u as usize];
        let cost = d.cost.iter().map(|(it, n)| format!("{} {}", n, ITEM_SHORT[*it as usize])).collect::<Vec<_>>().join(" · ");
        let (lx, lfo, lc) = tf(&font, format!("{}\n{}", d.name, cost), 10.0);
        c.entity(prod_row).with_children(|p| {
            p.spawn((Button, UiBtn::Produce(u),
                Node { width: Val::Px(126.0), height: Val::Px(40.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0, ..default() },
                BackgroundColor(BTN), BorderColor::all(BTN_BD), Visibility::Hidden, observe(on_btn)))
                .with_children(|q| { q.spawn((lx, lfo, lc, Txt::Prod(u))); });
        });
    }
    let urow = c.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).id();
    c.entity(sel).add_child(urow);
    spawn_btn(c, urow, UiBtn::Stop, "Стоп [X]", 10.0, 80.0, 26.0, &font);
    spawn_btn(c, urow, UiBtn::Lights, "Фары [L]", 10.0, 80.0, 26.0, &font);
    spawn_btn(c, urow, UiBtn::Dig, "Копать", 10.0, 80.0, 26.0, &font);
    spawn_btn(c, urow, UiBtn::Droids, "Дроиды", 10.0, 80.0, 26.0, &font);
    spawn_btn(c, urow, UiBtn::Army, "Армия", 10.0, 80.0, 26.0, &font);

    // Подсказка-задача (слева над палитрой).
    let (hx, hfo, hc) = tf(&font, String::new(), 11.0);
    c.spawn((Vis::HintBox, Node { position_type: PositionType::Absolute, left: Val::Px(12.0), bottom: Val::Px(BOT_H + 8.0),
        width: Val::Px(340.0), padding: UiRect::all(Val::Px(8.0)), ..default() }, BackgroundColor(PANEL)))
        .with_children(|p| { p.spawn((hx, hfo, hc, Txt::Hint)); });

    // Предупреждения сети (слева под топбаром).
    let (wx, wfo, wc) = tf(&font, String::new(), 11.0);
    c.spawn((Vis::WarnBox, Node { position_type: PositionType::Absolute, left: Val::Px(12.0), top: Val::Px(MINI_TOP),
        padding: UiRect::all(Val::Px(6.0)), ..default() }, BackgroundColor(PANEL), Visibility::Hidden))
        .with_children(|p| { p.spawn((wx, wfo, wc, Txt::Warn)); });

    // Тосты: до пяти строк по центру сверху.
    let toast_col = c.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(MINI_TOP), left: Val::Px(0.0), right: Val::Px(0.0),
        flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).id();
    c.entity(toast_col).with_children(|p| {
        for i in 0..5usize {
            let (tx, tfo, tc) = tf(&font, String::new(), 12.0);
            p.spawn((tx, tfo, tc, Txt::Toast(i), Vis::ToastV(i), Node { margin: UiRect::all(Val::Px(2.0)), ..default() }, Visibility::Hidden));
        }
    });

    // Миникарта (справа под топбаром) + кнопки базы и зума.
    let mini_col = c.spawn((Vis::Mini, Node { position_type: PositionType::Absolute, right: Val::Px(MINI_RIGHT), top: Val::Px(MINI_TOP),
        width: Val::Px(MINI), flex_direction: FlexDirection::Column, ..default() }, BackgroundColor(PANEL))).id();
    c.entity(mini_col).with_children(|p| {
        p.spawn((ImageNode::new(mini), Node { width: Val::Px(MINI), height: Val::Px(MINI), ..default() }));
    });
    let mrow = c.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).id();
    c.entity(mini_col).add_child(mrow);
    spawn_btn(c, mrow, UiBtn::Base, "База [H]", 10.0, 84.0, 24.0, &font);
    spawn_btn(c, mrow, UiBtn::Zin, "+", 12.0, 40.0, 24.0, &font);
    spawn_btn(c, mrow, UiBtn::Zout, "−", 12.0, 40.0, 24.0, &font);

    // Модалка технологий: 3 ветки x 4 уровня, статический скелет + тик-обновление.
    let tech = c.spawn((Vis::Tech, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0),
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(DIM_FULL), Visibility::Hidden)).id();
    let tpanel = c.spawn((Node { width: Val::Px(940.0), height: Val::Px(620.0), flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(10.0)), ..default() }, BackgroundColor(PANEL))).id();
    c.entity(tech).add_child(tpanel);
    c.entity(tpanel).with_children(|p| {
        let (tx, tfo, _) = tf(&font, String::from("ДРЕВО ТЕХНОЛОГИЙ"), 16.0);
        p.spawn((tx, tfo, TextColor(PURP)));
        let (dx, dfo, _) = tf(&font, String::from("Терминал физически поглощает ресурсы. Подведите к нему линии или поставьте рядом со Складом/Ядром."), 10.0);
        p.spawn((dx, dfo, TextColor(DIM)));
        let (gx, gfo, gc) = tf(&font, String::new(), 11.0);
        p.spawn((gx, gfo, gc, Txt::Prog));
    });
    spawn_btn(c, tpanel, UiBtn::OkBtn, "Закрыть [Esc]", 11.0, 140.0, 28.0, &font);
    let tcols = c.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).id();
    c.entity(tpanel).add_child(tcols);
    for b in 0..3u8 {
        let col = c.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Px(300.0), ..default() }).id();
        c.entity(tcols).add_child(col);
        c.entity(col).with_children(|p| {
            let (nx, nfo, _) = tf(&font, BRANCH_NAMES[b as usize].to_string(), 12.0);
            p.spawn((nx, nfo, TextColor(AMBER)));
        });
        for l in 0..4u8 {
            let lv = c.spawn((TechBox { b, l }, Node { flex_direction: FlexDirection::Column, margin: UiRect::all(Val::Px(3.0)),
                padding: UiRect::all(Val::Px(6.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                BackgroundColor(OFF), BorderColor::all(BTN_BD))).id();
            c.entity(col).add_child(lv);
            c.entity(lv).with_children(|p| {
                let (tx, tfo, tc) = tf(&font, format!("Ур. {} · {}", l + 1, TECH_NAMES[b as usize][l as usize]), 11.0);
                p.spawn((tx, tfo, tc));
                let (dx, dfo, _) = tf(&font, TECH_DESC[b as usize][l as usize].to_string(), 9.0);
                p.spawn((dx, dfo, TextColor(DIM)));
                let (rx, rfo, _) = tf(&font, String::new(), 10.0);
                p.spawn((rx, rfo, TextColor(AMBER), Txt::TechReq(b, l)));
            });
            let (bx, bfo, bc) = tf(&font, String::from("Исследовать"), 10.0);
            c.entity(lv).with_children(|p| {
                p.spawn((Button, UiBtn::Research(b, l),
                    Node { width: Val::Px(270.0), height: Val::Px(24.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), ..default() },
                    BackgroundColor(BTN), BorderColor::all(BTN_BD), Visibility::Hidden, observe(on_btn)))
                    .with_children(|q| { q.spawn((bx, bfo, bc, Txt::Res(b))); });
            });
        }
    }

    // Модалка схем: кнопка сохранения + перестраиваемый список.
    let schem = c.spawn((Vis::Schem, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0),
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(DIM_FULL), Visibility::Hidden)).id();
    let spanel = c.spawn((Node { width: Val::Px(520.0), flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(12.0)), ..default() }, BackgroundColor(PANEL))).id();
    c.entity(schem).add_child(spanel);
    c.entity(spanel).with_children(|p| {
        let (tx, tfo, _) = tf(&font, String::from("СХЕМЫ (Blueprints)"), 16.0);
        p.spawn((tx, tfo, TextColor(SKY)));
        let (dx, dfo, _) = tf(&font, String::from("Обведите свои постройки рамкой — схема запомнит здания, направления и линии. Развёртывание одним кликом."), 10.0);
        p.spawn((dx, dfo, TextColor(DIM)));
    });
    spawn_btn(c, spanel, UiBtn::SchemSave, "+ Сохранить схему с экрана [G]", 11.0, 480.0, 30.0, &font);
    let slist = c.spawn((SchemList, Node { flex_direction: FlexDirection::Column, ..default() })).id();
    c.entity(spanel).add_child(slist);
    spawn_btn(c, spanel, UiBtn::OkBtn, "Закрыть [Esc]", 11.0, 140.0, 28.0, &font);

    // Помощь: статичный текст, паритет строк с Help из App.tsx.
    let help_rows = [
        ("WASD / стрелки / край экрана", "камера"), ("Колесо", "зум"), ("B + ЛКМ (тянуть)", "бурение породы"),
        ("C", "логистика: рамка источников → клик по приёмнику"), ("V", "опора ЛЭП (зелёная линия — пролёт допустим)"),
        ("ПКМ", "отмена / приказ / снос своего здания"), ("T / Q / E", "технологии / пипетка / схемы"),
        ("1–0, Z, X, J, K, U, O, P, I, Y, N", "постройки"), ("R", "поворот прожектора"), ("L", "фары выбранных"),
        ("X", "стоп"), ("F", "скорость x2"), ("H", "к Ядру"), ("Space", "пауза"),
    ];
    let mut help_txt = String::from("УПРАВЛЕНИЕ\n");
    for (k, v) in help_rows { help_txt.push_str(&format!("{} — {}\n", k, v)); }
    help_txt.push_str("\nТьма: юниты и дроиды в темноте вдвое медленнее, турели не видят цели без света. Свет демаскирует базу.\n");
    help_txt.push_str("ЛЭП: опоры соединяются в единую сеть. Перегрузка жжёт кабель, длинные линии теряют мощность. Враг может врезать «узел-вампир».\n");
    help_txt.push_str("Конвейеры: свободные линии по кратчайшему пути. Юниты проходят поверх. Линию можно перерезать.\n");
    help_txt.push_str("Порода: сланец — быстро, гранит — после «Твёрдых пород», обсидиан — никогда.");
    let help = c.spawn((Vis::Help, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0),
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(DIM_FULL), Visibility::Hidden)).id();
    let hpanel = c.spawn((Node { width: Val::Px(560.0), flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(14.0)), ..default() }, BackgroundColor(PANEL))).id();
    c.entity(help).add_child(hpanel);
    c.entity(hpanel).with_children(|p| {
        let (tx, tfo, tc) = tf(&font, help_txt, 11.0);
        p.spawn((tx, tfo, tc));
    });
    spawn_btn(c, hpanel, UiBtn::OkBtn, "Понятно", 12.0, 520.0, 32.0, &font);

    // Пауза.
    let pause = c.spawn((Vis::Pause, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0),
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        Visibility::Hidden)).id();
    let ppanel = c.spawn((Node { width: Val::Px(400.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center,
        padding: UiRect::all(Val::Px(14.0)), ..default() }, BackgroundColor(PANEL))).id();
    c.entity(pause).add_child(ppanel);
    c.entity(ppanel).with_children(|p| {
        let (tx, tfo, _) = tf(&font, String::from("ПАУЗА"), 20.0);
        p.spawn((tx, tfo, TextColor(AMBER)));
        let (dx, dfo, _) = tf(&font, String::from("Симуляция остановлена — строить и отдавать приказы можно."), 10.0);
        p.spawn((dx, dfo, TextColor(DIM)));
    });
    spawn_btn(c, ppanel, UiBtn::Resume, "Продолжить [Space]", 11.0, 360.0, 30.0, &font);
    spawn_btn(c, ppanel, UiBtn::Restart, "Заново", 11.0, 360.0, 30.0, &font);
    spawn_btn(c, ppanel, UiBtn::ToMenu, "В меню", 11.0, 360.0, 30.0, &font);

    // Итоги матча.
    let over = c.spawn((Vis::Over, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0),
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(DIM_FULL), Visibility::Hidden)).id();
    let opanel = c.spawn((Node { width: Val::Px(460.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center,
        padding: UiRect::all(Val::Px(14.0)), ..default() }, BackgroundColor(PANEL))).id();
    c.entity(over).add_child(opanel);
    c.entity(opanel).with_children(|p| {
        let (tx, tfo, tc) = tf(&font, String::new(), 13.0);
        p.spawn((tx, tfo, tc, Txt::Over));
        let (fx, ffo, _) = tf(&font, String::new(), 11.0);
        p.spawn((fx, ffo, TextColor(DIM), Txt::OScores));
    });
    spawn_btn(c, opanel, UiBtn::Fame, "В зал славы", 11.0, 400.0, 30.0, &font);
    spawn_btn(c, opanel, UiBtn::Revenge, "Реванш [R]", 12.0, 400.0, 32.0, &font);
    spawn_btn(c, opanel, UiBtn::ToMenu, "Меню", 11.0, 400.0, 30.0, &font);

    // Стартовое меню в стиле веб-оригинала: бейдж движка, двухстрочный заголовок
    // с градиентным LOGISTICS, стеклянные карточки, выбор сложности, оранжевая кнопка.
    let art = menu_art(images);
    let menu = c.spawn((Vis::Menu, Node { position_type: PositionType::Absolute, top: Val::Px(0.0), left: Val::Px(0.0),
        right: Val::Px(0.0), bottom: Val::Px(0.0), flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() },
        BackgroundColor(Color::srgb(0.01, 0.012, 0.02)))).id();
    // Фон — первым ребёнком, под контентом.
    c.entity(menu).with_children(|p| {
        p.spawn((ImageNode::new(art.bg.clone()), Node { position_type: PositionType::Absolute,
            top: Val::Px(0.0), left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0), ..default() }));
    });
    // Бейдж движка.
    c.entity(menu).with_children(|p| {
        p.spawn((Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::Center,
            align_items: AlignItems::Center, padding: UiRect { left: Val::Px(14.0), right: Val::Px(14.0),
            top: Val::Px(4.0), bottom: Val::Px(4.0) }, border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(10.0)), ..default() },
            BackgroundColor(Color::srgba(0.984, 0.749, 0.141, 0.07)), BorderColor::all(GOLD_BD)))
            .with_children(|q| {
                let (tx, tfo, _) = tf(&font, String::from("RUST · BEVY · NATIVE"), 11.0);
                q.spawn((tx, tfo, TextColor(GOLD)));
            });
    });
    // Заголовок: белая строка + градиентное слово побуквенно + подзаголовок.
    c.entity(menu).with_children(|p| {
        let (t1, f1, _) = tf(&font, String::from("DEEP VEIN"), 62.0);
        p.spawn((t1, f1, TextColor(Color::srgb(0.96, 0.96, 0.98))));
        let (tt, ttf, _) = tf(&font, String::new(), 62.0);
        p.spawn((tt, ttf, TextColor(Color::WHITE))).with_children(|s| {
            let word = "LOGISTICS";
            for (i, ch) in word.chars().enumerate() {
                let (_, sf, _) = tf(&font, String::new(), 62.0);
                s.spawn((TextSpan(ch.to_string()), sf, TextColor(grad_title(i as f32 / (word.len() - 1) as f32))));
            }
        });
        let (dx, dfo, _) = tf(&font, String::from("«Глубинная Жила» — подземная RTS: бурите породу, освещайте туннели, стройте логистику и рвите сети врага."), 13.0);
        p.spawn((dx, dfo, TextColor(GRAY_TXT)));
    });
    // Стеклянные карточки особенностей, 2 ряда по 3.
    let mut fi = 0usize;
    for _ in 0..2 {
        let r = c.spawn(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::Center,
            column_gap: Val::Px(12.0), ..default() }).id();
        c.entity(menu).add_child(r);
        c.entity(r).with_children(|p| {
            for _ in 0..3 {
                let (t, d) = FEATS[fi];
                let icon = art.icons[fi].clone();
                fi += 1;
                p.spawn((Node { width: Val::Px(270.0), flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(12.0)), border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)), row_gap: Val::Px(4.0), ..default() },
                    BackgroundColor(CARD_BG), BorderColor::all(CARD_BD))).with_children(|q| {
                    q.spawn((ImageNode::new(icon), Node { width: Val::Px(30.0), height: Val::Px(30.0), ..default() }));
                    let (tx, tfo, _) = tf(&font, t.to_string(), 13.0);
                    q.spawn((tx, tfo, TextColor(INK)));
                    let (dx, dfo, _) = tf(&font, d.to_string(), 10.0);
                    q.spawn((dx, dfo, TextColor(GRAY_TXT)));
                });
            }
        });
    }
    // Выбор сложности.
    let drow = c.spawn(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::Center,
        column_gap: Val::Px(12.0), ..default() }).id();
    c.entity(menu).add_child(drow);
    for d in 0..3u8 {
        spawn_diff(c, drow, d, &font);
    }
    // Оранжевая кнопка старта с нативным градиентом и свечением.
    c.entity(menu).with_children(|p| {
        p.spawn((Button, UiBtn::Start,
            Node { width: Val::Px(280.0), height: Val::Px(58.0), flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center, align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(12.0)), column_gap: Val::Px(8.0),
                margin: UiRect::all(Val::Px(4.0)), ..default() },
            BackgroundGradient(vec![Gradient::Linear(LinearGradient::new(LinearGradient::TO_RIGHT,
                vec![ColorStop::auto(START_L), ColorStop::auto(START_R)]))]),
            BoxShadow(vec![ShadowStyle { color: Color::srgba(0.976, 0.451, 0.086, 0.45),
                x_offset: Val::Px(0.0), y_offset: Val::Px(0.0),
                spread_radius: Val::Px(2.0), blur_radius: Val::Px(24.0) }]),
            observe(on_btn)))
            .with_children(|q| {
                q.spawn((ImageNode::new(art.tri.clone()), Node { width: Val::Px(18.0), height: Val::Px(18.0), ..default() }));
                let (tx, tfo, _) = tf(&font, String::from("СПУСТИТЬСЯ"), 17.0);
                q.spawn((tx, tfo, TextColor(BTN_INK)));
            });
    });
    // Подсказка, помощь, зал славы, подпись движка.
    c.entity(menu).with_children(|p| {
        let (hx, hfo, _) = tf(&font, String::from("Матч 20–40 минут · уничтожьте ядро врага на северо-востоке"), 11.0);
        p.spawn((hx, hfo, TextColor(GRAY_TXT)));
    });
    c.entity(menu).with_children(|p| {
        p.spawn((Button, UiBtn::MenuHelp,
            Node { width: Val::Px(200.0), height: Val::Px(32.0), justify_content: JustifyContent::Center,
                align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)), BorderColor::all(CARD_BD), observe(on_btn)))
            .with_children(|q| {
                let (tx, tfo, _) = tf(&font, String::from("Управление"), 11.0);
                q.spawn((tx, tfo, TextColor(INK)));
            });
    });
    c.entity(menu).with_children(|p| {
        let (fx, ffo, _) = tf(&font, String::new(), 11.0);
        p.spawn((fx, ffo, TextColor(AMBER), Txt::MScores));
        let (ex, efo, _) = tf(&font, String::from("Ядро симуляции — Rust (deep-vein-sim) · нативный клиент Bevy"), 9.0);
        p.spawn((ex, efo, TextColor(FAINT)));
    });
}

// ── новая игра / реванш: сброс сима, камеры, режимов и эффектов ──
pub fn start_game(sim: &mut SimRes, view: &mut View2, mode: &mut Mode, snap: &mut Snap, fx: &mut Fx, upos: &mut Upos, toasts: &mut Toasts, seed: u32, vw: f32, vh: f32) {
    let s = deep_vein_sim::sim::Sim::new(seed, mode.diff);
    let (cx, cy) = s.core_pos(TEAM_PLAYER);
    *sim = SimRes(s);
    view.x = cx * T - vw * 0.5; view.y = cy * T - vh * 0.5; view.zoom = 1.0;
    mode.kind = 0; mode.build = -1; mode.sel_bld = 0; mode.sel_units.clear(); mode.drag = None;
    mode.paused = false; mode.over = false; mode.dir = 0;
    mode.screen = 1; mode.speed = 1; mode.tech_open = false; mode.schem_open = false; mode.help_open = false;
    mode.placing_schem = -1; mode.logi_src.clear();
    snap.s = sim.0.snapshot(); snap.bytes = sim.0.map_bytes(); snap.t = 0.0; snap.acc = 0.0; snap.ui = 1.0;
    *fx = Fx::default(); *upos = Upos::default();
    toasts.0.clear();
}

// ── выбор постройки с гейтом по технологии (общее для кнопок и клавиш) ──
pub fn select_build(kind: i32, tech: &[u8; 3], mode: &mut Mode, toasts: &mut Toasts) {
    if kind < 0 || (kind as usize) >= B_COUNT { return; }
    let d = &BDEFS[kind as usize];
    if !d.buildable { return; }
    if let Some((b, l)) = d.tech {
        if tech[b as usize] < l {
            push_toast(toasts, format!("Нужно исследование: {}, ур. {}", BRANCH_NAMES[b as usize], l));
            return;
        }
    }
    mode.kind = 3; mode.build = kind; mode.placing_schem = -1;
    mode.tech_open = false; mode.schem_open = false;
}

fn center_core(sim: &SimRes, view: &mut View2, vw: f32, vh: f32) {
    let (cx, cy) = sim.0.core_pos(TEAM_PLAYER);
    view.x = cx * T - vw / view.zoom * 0.5; view.y = cy * T - vh / view.zoom * 0.5;
}

fn cmd_ok(v: &Value) -> bool { v["ok"].as_bool().unwrap_or(false) }
fn cmd_err(v: &Value) -> String { v["e"].as_str().unwrap_or("Нельзя").to_string() }

// ── диспетчер всех кнопок ──
#[allow(clippy::too_many_arguments)]
fn on_btn(
    act: On<Activate>, qb: Query<&UiBtn>,
    mut sim: ResMut<SimRes>, mut view: ResMut<View2>, mut mode: ResMut<Mode>, mut snap: ResMut<Snap>,
    mut fx: ResMut<Fx>, mut upos: ResMut<Upos>, mut toasts: ResMut<Toasts>, mut scores: ResMut<Scores>,
    windows: Query<&Window>, time: Res<Time>,
) {
    let Ok(id) = qb.get(act.entity) else { return };
    let id = *id;
    let (vw, vh) = windows.single().map(|w| (w.width(), w.height())).unwrap_or((1600.0, 900.0));
    let seed = (time.elapsed_secs() * 1000.0) as u32 + 1;
    match id {
        UiBtn::Start => start_game(&mut sim, &mut view, &mut mode, &mut snap, &mut fx, &mut upos, &mut toasts, seed, vw, vh),
        UiBtn::Diff(d) => { mode.diff = d.min(2); }
        UiBtn::MenuHelp | UiBtn::Help => { mode.help_open = true; }
        UiBtn::OkBtn => { mode.tech_open = false; mode.schem_open = false; mode.help_open = false; }
        UiBtn::Speed => { mode.speed = if mode.speed == 1 { 2 } else { 1 }; }
        UiBtn::Pause => { if !mode.over { mode.paused = !mode.paused; } }
        UiBtn::Resume => { mode.paused = false; }
        UiBtn::Restart | UiBtn::Revenge => start_game(&mut sim, &mut view, &mut mode, &mut snap, &mut fx, &mut upos, &mut toasts, seed, vw, vh),
        UiBtn::ToMenu => { mode.screen = 0; mode.paused = false; }
        UiBtn::ModeBtn(m) => {
            if mode.paused { return; }
            mode.kind = if mode.kind == m { 0 } else { m };
            mode.build = -1; mode.placing_schem = -1;
        }
        UiBtn::TechTgl => { mode.tech_open = !mode.tech_open; mode.schem_open = false; }
        UiBtn::SchemTgl => { mode.schem_open = !mode.schem_open; mode.tech_open = false; }
        UiBtn::VBuild => {
            if mode.paused { return; }
            let k = if sim.0.tech[1] >= 2 { 12 } else { 11 };
            select_build(k, &sim.0.tech, &mut mode, &mut toasts);
        }
        UiBtn::Build(k) => {
            if mode.paused { return; }
            select_build(k, &sim.0.tech, &mut mode, &mut toasts);
        }
        UiBtn::Produce(u) => {
            if mode.sel_bld == 0 { return; }
            let r = sim.0.command(&json!({"t": "produce", "id": mode.sel_bld, "u": u}));
            if !cmd_ok(&r) { push_toast(&mut toasts, cmd_err(&r)); }
        }
        UiBtn::Stop => { let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": "stop"})); }
        UiBtn::Lights => { let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": "lights"})); }
        UiBtn::Dig => { let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": "dig"})); }
        UiBtn::Droids => {
            mode.sel_units = sim.0.units.values().filter(|u| u.team == TEAM_PLAYER && u.kind == U::Droid).map(|u| u.id).collect();
            mode.sel_bld = 0;
        }
        UiBtn::Army => {
            mode.sel_units = sim.0.units.values().filter(|u| u.team == TEAM_PLAYER && u.kind != U::Droid).map(|u| u.id).collect();
            mode.sel_bld = 0;
        }
        UiBtn::Research(b, _) => {
            let _ = sim.0.command(&json!({"t": "research", "b": b}));
            push_toast(&mut toasts, format!("Цель исследований: {}", BRANCH_NAMES[b as usize]));
        }
        UiBtn::SchemSave => { mode.kind = 4; mode.build = -1; mode.schem_open = false; }
        UiBtn::SchemPlace(i) => { mode.placing_schem = i as i32; mode.schem_open = false; mode.kind = 0; }
        UiBtn::SchemDel(i) => { let _ = sim.0.command(&json!({"t": "schem_del", "i": i})); }
        UiBtn::Fame => {
            if scores.saved || snap.s.is_null() { return; }
            scores.list.push(("Командир".to_string(), snap.s["score"].as_u64().unwrap_or(0) as u32,
                snap.s["over"].as_u64().unwrap_or(0) == 1, snap.s["time"].as_f64().unwrap_or(0.0) as f32));
            scores.saved = true;
        }
        UiBtn::Base => center_core(&sim, &mut view, vw, vh),
        UiBtn::Zin => { view.zoom = (view.zoom * 1.25).clamp(0.32, 2.4); }
        UiBtn::Zout => { view.zoom = (view.zoom * 0.8).clamp(0.32, 2.4); }
    }
}

// ── курсор над интерфейсом: мировые клики и краевой пан туда не ходят ──
pub fn over_ui(sx: f32, sy: f32, vw: f32, vh: f32, mode: &Mode, s: &Value) -> bool {
    if mode.screen == 0 || mode.tech_open || mode.schem_open || mode.help_open || mode.over { return true; }
    if sy < TOP_H + 4.0 || sy > vh - BOT_H - 6.0 { return true; }
    let sel_vis = mode.sel_bld != 0 || !mode.sel_units.is_empty() || !mode.logi_src.is_empty();
    if sel_vis && sx > vw - SEL_W - 14.0 && sy > vh - BOT_H - 8.0 - SEL_H { return true; }
    if sx > vw - MINI - MINI_RIGHT - 12.0 && sy < MINI_TOP + MINI + 36.0 { return true; }
    if sx < 366.0 && sy > vh - BOT_H - 70.0 { return true; }
    let siph = s["power"]["siph"].as_f64().unwrap_or(0.0);
    let (gen, dem) = (s["power"]["gen"].as_f64().unwrap_or(0.0), s["power"]["dem"].as_f64().unwrap_or(0.0));
    if (siph > 0.0 || dem > gen) && sx < 390.0 && sy > MINI_TOP - 2.0 && sy < MINI_TOP + 70.0 { return true; }
    if mode.paused && (sx - vw * 0.5).abs() < 215.0 && (sy - vh / 3.0).abs() < 115.0 { return true; }
    false
}

// ── клик по миникарте: центрирование камеры ──
pub fn mini_go(sx: f32, sy: f32, vw: f32, vh: f32, view: &mut View2) -> bool {
    let (x0, y0) = (vw - MINI - MINI_RIGHT, MINI_TOP);
    if sx < x0 || sx > x0 + MINI || sy < y0 || sy > y0 + MINI { return false; }
    let wx = (sx - x0) / MINI * MAP_W as f32 * T;
    let wy = (sy - y0) / MINI * MAP_H as f32 * T;
    view.x = wx - vw / view.zoom * 0.5; view.y = wy - vh / view.zoom * 0.5;
    true
}

fn fmt_time(s: f64) -> String { format!("{}:{:02}", (s / 60.0).floor() as u32, (s % 60.0).floor() as u32) }
fn su(v: &Value, i: usize) -> u64 { v[i].as_u64().unwrap_or(0) }
fn sf(v: &Value, i: usize) -> f64 { v[i].as_f64().unwrap_or(0.0) }
fn tech_lv(s: &Value, b: usize) -> u8 { s["tech"][b].as_u64().unwrap_or(1) as u8 }
fn stock_n(s: &Value, i: usize) -> u64 { s["stock"][i].as_u64().unwrap_or(0) }

// ── контекстная подсказка-задача (цепочка из game.ts hint) ──
fn hint(s: &Value) -> String {
    let has = |k: u64| s["blds"].as_array().map(|a| a.iter().any(|b| su(b, 2) == 0 && su(b, 1) == k)).unwrap_or(false);
    if !has(1) { return String::from("Поставьте Бур [1] на жилу (цветные точки на полу) рядом с Ядром"); }
    if !s["lines"].as_array().map(|a| a.iter().any(|l| su(l, 1) == 0)).unwrap_or(false) {
        return String::from("Логистика [C]: кликните по буру, затем по Ядру — проложится конвейер");
    }
    let dig_n = s["dig"].as_array().map(|a| a.len()).unwrap_or(0);
    if dig_n == 0 && !has(2) { return String::from("Бурение [B]: выделите породу — дроиды прокопают зал"); }
    if !has(2) { return String::from("Поставьте Плавильню [2] и подведите к ней линию от буров"); }
    if !has(14) && !has(15) { return String::from("Тьма замедляет и слепит турели: Лампа [5] + Малая опора ЛЭП [4]"); }
    if !has(7) { return String::from("Исследовательский терминал [9] → Технологии [T]"); }
    let (gen, dem) = (s["power"]["gen"].as_f64().unwrap_or(0.0), s["power"]["dem"].as_f64().unwrap_or(0.0));
    if dem > gen { return String::from("Дефицит энергии: Угольный генератор [3] (нужен уголь с линии)"); }
    if !s["enemy"]["known"].as_bool().unwrap_or(false) {
        return String::from("Враг далеко и невидим. Пробурите туннель на северо-восток и ведите багги с фарами");
    }
    String::from("Штурмуйте ядро врага: танки [0] сами бурят сланец. Режьте их ЛЭП и конвейеры")
}

fn buf_str(arr: &Value) -> String {
    let mut o = Vec::new();
    if let Some(a) = arr.as_array() {
        let mut k = 0;
        while k + 1 < a.len() {
            let it = a[k].as_u64().unwrap_or(0) as usize;
            o.push(format!("{}:{}", ITEM_SHORT.get(it).unwrap_or(&"?"), a[k + 1].as_u64().unwrap_or(0)));
            k += 2;
        }
    }
    o.join(" ")
}

fn scores_str(list: &[(String, u32, bool, f32)]) -> String {
    if list.is_empty() { return String::new(); }
    list.iter().take(5).enumerate().map(|(i, (n, sc, win, t))|
        format!("{}. {} {} · {} — {}", i + 1, n, if *win { "победа" } else { "бой" }, fmt_time(*t as f64), sc)
    ).collect::<Vec<_>>().join("\n")
}

// ── тик UI: тексты/цвета/видимость по каденсу 0.15с (как emit в вебе) ──
//
// ВАЖНО: в каждой системе — не больше одного мутабельного запроса на компонент.
// Два `Query<&mut Text>` с разными With-маркерами Bevy считает конфликтом
// (паника B0001: With<A> не исключает With<B>), поэтому все тексты и корни
// различаются enum-маркерами Txt/Vis внутри одного запроса.
#[allow(clippy::too_many_arguments)]
pub fn ui_tick(
    time: Res<Time>, mut snap: ResMut<Snap>, mode: Res<Mode>, mut toasts: ResMut<Toasts>,
    mut q_txt: Query<(&Txt, &mut Text)>,
    mut q_btn_bg: Query<(&UiBtn, &mut BackgroundColor)>,
) {
    let dt = time.delta_secs();
    for t in toasts.0.iter_mut() { t.ttl -= dt; }
    toasts.0.retain(|t| t.ttl > 0.0);
    if snap.ui < 0.15 { return; }
    snap.ui = 0.0;
    let s = snap.s.clone();
    let in_game = mode.screen == 1 && !s.is_null();
    for (id, mut t) in &mut q_txt {
        match *id {
            Txt::Top => {
                // Топбар одной строкой: склады, сеть, армия, фаза, враг, счёт.
                **t = if !in_game { String::new() } else {
                    let mut chips = Vec::new();
                    for i in STOCK_TOP { let v = stock_n(&s, i); if v > 0 || [5, 9, 10].contains(&i) { chips.push(format!("{} {}", ITEM_SHORT[i], v)); } }
                    let (gen, dem) = (s["power"]["gen"].as_f64().unwrap_or(0.0).round(), s["power"]["dem"].as_f64().unwrap_or(0.0).round());
                    let enemy = if s["enemy"]["known"].as_bool().unwrap_or(false) { format!("{}", s["enemy"]["hp"].as_f64().unwrap_or(0.0).round()) } else { String::from("разведка") };
                    format!("DEEP VEIN · {} · {}/{} кВт · др{} арм{} · {} {} · враг {} · {}",
                        chips.join(" "), gen, dem, s["droids"].as_u64().unwrap_or(0), s["army"].as_u64().unwrap_or(0),
                        PHASES[s["phase"].as_u64().unwrap_or(0).min(3) as usize], fmt_time(s["time"].as_f64().unwrap_or(0.0)),
                        enemy, s["score"].as_u64().unwrap_or(0))
                };
            }
            Txt::Speed => { **t = if mode.speed == 2 { String::from("x2") } else { String::from("x1") }; }
            Txt::Build(k) => {
                let kk = (k as usize).min(B_COUNT - 1);
                let d = &BDEFS[kk];
                let short = short_name(d.name);
                let locked = d.tech.map(|(b, l)| tech_lv(&s, b) < l).unwrap_or(false);
                **t = if locked {
                    format!("[{}]\n{}\nзамок ур.{}", d.key.to_uppercase(), short, d.tech.map(|(_, l)| l).unwrap_or(0))
                } else {
                    let cost = if d.cost.is_empty() { String::from("—") } else { d.cost.iter().map(|(_, n)| n.to_string()).collect::<Vec<_>>().join("·") };
                    format!("[{}]\n{}\n{}", d.key.to_uppercase(), short, cost)
                };
            }
            _ => {}
        }
    }
    update_palette(&mut q_btn_bg, &mode, &s);
}

fn update_palette(q_btn_bg: &mut Query<(&UiBtn, &mut BackgroundColor)>, mode: &Mode, s: &Value) {
    for (id, mut bg) in &mut *q_btn_bg {
        bg.0 = match *id {
            UiBtn::ModeBtn(m) => if mode.kind == m { ON_SKY } else { BTN },
            UiBtn::TechTgl => if mode.tech_open { ON_SKY } else { BTN },
            UiBtn::SchemTgl => if mode.schem_open { ON_SKY } else { BTN },
            UiBtn::VBuild => if mode.kind == 3 && (mode.build == 11 || mode.build == 12) { ON_GRN } else { BTN },
            UiBtn::Speed => if mode.speed == 2 { ON_AMBER } else { BTN },
            UiBtn::Build(k) => {
                let d = &BDEFS[(k as usize).min(B_COUNT - 1)];
                let locked = d.tech.map(|(b, l)| tech_lv(s, b) < l).unwrap_or(false);
                let afford = d.cost.iter().all(|(it, n)| stock_n(s, *it as usize) >= *n as u64);
                if mode.kind == 3 && mode.build == k { ON_AMBER } else if locked || !afford { OFF } else { BTN }
            }
            _ => continue,
        };
    }
}

fn vis(b: bool) -> Visibility { if b { Visibility::Inherited } else { Visibility::Hidden } }

// ── панель выбора, подсказки, предупреждения, тосты ──
#[allow(clippy::too_many_arguments)]
pub fn ui_sel(
    time: Res<Time>, snap: Res<Snap>, mode: Res<Mode>, toasts: Res<Toasts>, mut cad: Local<f32>,
    mut q_txt: Query<(&Txt, &mut Text, &mut TextColor)>,
    mut q_vis: Query<(Option<&UiBtn>, Option<&Vis>, &mut Visibility)>,
    mut q_pbg: Query<(&UiBtn, &mut BackgroundColor, Option<&mut BorderColor>, Option<&mut BoxShadow>)>,
) {
    *cad += time.delta_secs();
    if *cad < 0.15 { return; }
    *cad = 0.0;
    let s = &snap.s;
    let in_game = mode.screen == 1 && !s.is_null();
    let b = if in_game && mode.sel_bld != 0 {
        s["blds"].as_array().and_then(|a| a.iter().find(|b| su(b, 0) == mode.sel_bld as u64))
    } else { None };
    let sel_u: Vec<&Value> = if in_game {
        s["units"].as_array().map(|a| a.iter().filter(|u| mode.sel_units.contains(&(su(u, 0) as u32))).collect()).unwrap_or_default()
    } else { Vec::new() };
    let units_branch = b.is_none() && !sel_u.is_empty();
    let logi_branch = b.is_none() && sel_u.is_empty() && in_game && !mode.logi_src.is_empty();
    let show_sel = b.is_some() || units_branch || logi_branch;

    // Готовим строки панели заранее, раскладываем по сущностям в одном проходе.
    let mut title = (String::new(), INK);
    let mut desc = String::new();
    let mut buf = String::new();
    let mut aux = String::new();
    let mut producers: Vec<u8> = Vec::new();
    if let Some(b) = b {
        let kind = su(b, 1) as usize;
        let d = &BDEFS[kind.min(B_COUNT - 1)];
        let bc = BCOL[kind.min(B_COUNT - 1)];
        title = (d.name.to_string(), Color::srgb(bc[0], bc[1], bc[2]));
        let hp = if sf(b, 7) > 0.0 { sf(b, 6) / sf(b, 7) * 100.0 } else { 100.0 };
        desc = format!("{}\n{}% · КПД {}%", d.desc, hp.round(), (sf(b, 8) * 100.0).round());
        let mut lines = Vec::new();
        let inn = buf_str(&b[13]);
        if kind != 0 && !inn.is_empty() { lines.push(format!("Вход: {}", inn)); }
        let out = buf_str(&b[14]);
        if !out.is_empty() { lines.push(format!("Выход: {}", out)); }
        if kind == 16 || kind == 17 { lines.push(format!("Патроны: {}", sf(b, 11).round())); }
        buf = lines.join("\n");
        let mut alines = Vec::new();
        if b[15].as_array().map(|a| !a.is_empty()).unwrap_or(false) {
            let q: Vec<String> = b[15].as_array().unwrap().iter()
                .map(|u| UDEFS[u.as_u64().unwrap_or(0).min(5) as usize].name.split(' ').next().unwrap_or("?").to_string()).collect();
            let pr = if sf(b, 10) > 0.0 { format!(" ({}%)", (sf(b, 10) * 100.0).round()) } else { String::new() };
            alines.push(format!("Очередь: {}{}", q.join(", "), pr));
        }
        if kind == 7 {
            alines.push(if s["research"].is_null() { String::from("Выберите цель в Технологиях [T]") }
                else { format!("Цель: {}", BRANCH_NAMES[s["research"]["b"].as_u64().unwrap_or(0).min(2) as usize]) });
        }
        aux = alines.join("\n");
        producers = if kind == 6 { vec![1, 2, 3, 4] } else if kind == 0 { vec![0] } else { Vec::new() };
    } else if units_branch {
        title = (format!("Выбрано: {}", mode.sel_units.len()), GRN);
        desc = sel_u.iter().take(4).map(|u| {
            let hp = if sf(u, 7) > 0.0 { sf(u, 6) / sf(u, 7) * 100.0 } else { 100.0 };
            format!("{} — {}% · патроны {}", UDEFS[su(u, 1).min(5) as usize].name, hp.round(), sf(u, 8).round())
        }).collect::<Vec<_>>().join("\n");
        aux = String::from("ПКМ — атака/движение (Shift — только идти). Кроты: ПКМ по ЛЭП врага — вампир, по линии — мина.");
    } else if logi_branch {
        title = (format!("Логистика: источников {}", mode.logi_src.len()), SKY);
        desc = String::from("Кликните по зданию-приёмнику — линия проложится сама. Рамкой можно выбрать несколько источников.");
    }
    let droid = sel_u.iter().any(|u| su(u, 1) == 0);
    let lights = sel_u.iter().any(|u| (su(u, 10) & 1) == 1);
    let bkind = b.map(|b| su(b, 1)).unwrap_or(99);
    let hint_s = if in_game { format!("Задача: {}", hint(s)) } else { String::new() };
    let siph = s["power"]["siph"].as_f64().unwrap_or(0.0);
    let (gen, dem) = (s["power"]["gen"].as_f64().unwrap_or(0.0), s["power"]["dem"].as_f64().unwrap_or(0.0));
    let show_warn = in_game && (siph > 0.0 || dem > gen);
    let mut wlines = Vec::new();
    if siph > 0.0 { wlines.push(format!("УТЕЧКА ЭНЕРГИИ −{} кВт: ищите врезку вдоль ЛЭП", siph.round())); }
    if dem > gen { wlines.push(format!("Блэкаут: {}/{} кВт", gen.round(), dem.round())); }
    let warn_s = wlines.join("\n");
    let buf_have = |it: usize| -> u64 {
        b.and_then(|b| b[13].as_array()).map(|a| {
            let mut k = 0;
            while k + 1 < a.len() {
                if a[k].as_u64().unwrap_or(99) as usize == it { return a[k + 1].as_u64().unwrap_or(0); }
                k += 2;
            }
            0
        }).unwrap_or(0)
    };

    for (id, mut t, mut c) in &mut q_txt {
        match *id {
            Txt::SelTitle => { **t = title.0.clone(); c.0 = title.1; }
            Txt::SelDesc => { **t = desc.clone(); }
            Txt::SelBuf => { **t = buf.clone(); }
            Txt::SelAux => { **t = aux.clone(); }
            Txt::Prod(u) => {
                let ud = &UDEFS[(u as usize).min(5)];
                let locked = ud.tech.map(|(br, l)| tech_lv(s, br) < l).unwrap_or(false);
                let cost = ud.cost.iter().map(|(it, n)| format!("{} {}", n, ITEM_SHORT[*it as usize])).collect::<Vec<_>>().join(" · ");
                **t = if locked { format!("{} (ур.{})\n{}", ud.name, ud.tech.map(|(_, l)| l).unwrap_or(0), cost) } else { format!("{}\n{}", ud.name, cost) };
            }
            Txt::Hint => { **t = hint_s.clone(); }
            Txt::Warn => { **t = warn_s.clone(); }
            Txt::Toast(i) => {
                if i < toasts.0.len() {
                    let r = &toasts.0[i];
                    **t = r.text.clone();
                    c.0 = match r.kind { 1 => GRN, 2 => AMBER, 3 => RED, _ => SKY };
                } else {
                    **t = String::new();
                }
            }
            _ => {}
        }
    }
    for (btn, root, mut v) in &mut q_vis {
        if let Some(b) = btn {
            *v = match *b {
                UiBtn::Produce(u) => vis(producers.contains(&u)),
                UiBtn::Stop | UiBtn::Army | UiBtn::Lights => vis(units_branch),
                UiBtn::Dig => vis(units_branch && droid),
                UiBtn::Droids => vis(units_branch && !droid),
                _ => continue,
            };
        } else if let Some(r) = root {
            *v = match *r {
                Vis::SelBox => vis(show_sel),
                Vis::WarnBox => vis(show_warn),
                Vis::ToastV(i) => vis(i < toasts.0.len()),
                _ => continue,
            };
        }
    }
    for (id, mut bg, mut bd, mut sh) in &mut q_pbg {
        match *id {
            UiBtn::Produce(u) => {
                let ud = &UDEFS[(u as usize).min(5)];
                let locked = ud.tech.map(|(br, l)| tech_lv(s, br) < l).unwrap_or(false);
                let can = !locked && ud.cost.iter().all(|(it, n)| {
                    let have = if bkind == 0 { stock_n(s, *it as usize) } else { buf_have(*it as usize) };
                    have >= *n as u64
                });
                bg.0 = if can { ON_GRN } else { OFF };
            }
            UiBtn::Lights => { bg.0 = if units_branch && lights { ON_AMBER } else { BTN }; }
            UiBtn::Diff(d) => {
                let sel = mode.diff == d;
                bg.0 = if sel { DIFF_ON } else { CARD_BG };
                if let Some(bd) = bd { *bd = BorderColor::all(if sel { GOLD_BD } else { CARD_BD }); }
                if let Some(sh) = sh { sh.0 = if sel { vec![diff_glow()] } else { Vec::new() }; }
            }
            _ => continue,
        }
    }
}

// ── модалки, пауза, итоги, меню ──
#[allow(clippy::too_many_arguments)]
pub fn ui_modal(
    time: Res<Time>, snap: Res<Snap>, mode: Res<Mode>, scores: Res<Scores>, h: Res<Handles>, mut cad: Local<f32>,
    mut commands: Commands, mut schem_sig: Local<String>,
    mut q_txt: Query<(&Txt, &mut Text, &mut TextColor)>,
    mut q_vis: Query<(Option<&UiBtn>, Option<&Vis>, &mut Visibility)>,
    mut q_tbox: Query<(&TechBox, &mut BackgroundColor)>,
    q_list: Query<Entity, With<SchemList>>, q_rows: Query<Entity, With<SchemRow>>,
) {
    *cad += time.delta_secs();
    if *cad < 0.15 { return; }
    *cad = 0.0;
    let s = &snap.s;
    let in_game = mode.screen == 1 && !s.is_null();
    let show_tech = in_game && mode.tech_open;
    let show_schem = in_game && mode.schem_open;
    let show_pause = in_game && mode.paused && !mode.over;
    let show_over = mode.screen == 1 && mode.over;
    for (btn, root, mut v) in &mut q_vis {
        if let Some(b) = btn {
            match *b {
                UiBtn::Research(bb, l) => { *v = vis(show_tech && tech_lv(s, bb as usize) == l); }
                UiBtn::Fame => { *v = vis(!scores.saved); }
                _ => {}
            }
        } else if let Some(r) = root {
            *v = match *r {
                Vis::Top | Vis::Bot | Vis::HintBox | Vis::Mini => vis(in_game),
                Vis::Tech => vis(show_tech),
                Vis::Schem => vis(show_schem),
                Vis::Help => vis(mode.help_open),
                Vis::Pause => vis(show_pause),
                Vis::Over => vis(show_over),
                Vis::Menu => vis(mode.screen == 0),
                _ => continue,
            };
        }
    }

    let prog_s = if !in_game || s["research"].is_null() { String::new() } else {
        let b = s["research"]["b"].as_u64().unwrap_or(0).min(2) as usize;
        let lvl = s["research"]["lvl"].as_u64().unwrap_or(1);
        let mut o = format!("Идёт исследование: {} · ур. {}", BRANCH_NAMES[b], lvl + 1);
        if let Some(need) = s["research"]["need"].as_array() {
            let parts: Vec<String> = need.iter().map(|n| {
                format!("{}: {}/{}", ITEM_SHORT[n[0].as_u64().unwrap_or(0).min(12) as usize],
                    n[1].as_u64().unwrap_or(0), n[2].as_u64().unwrap_or(0))
            }).collect();
            o.push_str(&format!("\n{}", parts.join(" · ")));
        }
        if !s["research"]["term"].as_bool().unwrap_or(false) { o.push_str("\nНет исследовательского терминала [9]!"); }
        o
    };
    let res_b = if s["research"].is_null() { 99 } else { s["research"]["b"].as_u64().unwrap_or(99) as u8 };
    let win = s["over"].as_u64().unwrap_or(0) == 1;
    let over_s = if show_over {
        format!("{}\n{}\nОчки {} · Убито {} · Снесено {} · Линий {}\nВолн: {} · Время: {} · {}",
            if win { "ПОБЕДА" } else { "ПОРАЖЕНИЕ" },
            if win { "Ядро врага уничтожено. Подземелье наше." } else { "Ваше ядро разрушено. Сеть не выдержала." },
            s["score"].as_u64().unwrap_or(0), s["stats"]["kills"].as_u64().unwrap_or(0),
            s["stats"]["razed"].as_u64().unwrap_or(0), s["stats"]["cut"].as_u64().unwrap_or(0),
            s["stats"]["waves"].as_u64().unwrap_or(0), fmt_time(s["time"].as_f64().unwrap_or(0.0)),
            DIFFS[mode.diff.min(2) as usize].0)
    } else { String::new() };
    let sc = scores_str(&scores.list);
    let scores_s = if sc.is_empty() { String::new() } else { format!("Зал славы:\n{}", sc) };
    for (id, mut t, mut c) in &mut q_txt {
        match *id {
            Txt::Prog => { **t = prog_s.clone(); }
            Txt::TechReq(b, l) => {
                **t = if in_game && tech_lv(s, b as usize) == l && l > 0 {
                    tech_req(b as usize, l).iter()
                        .map(|(it, n)| format!("{} {}/{}", ITEM_SHORT[*it as usize], stock_n(s, *it as usize), n))
                        .collect::<Vec<_>>().join(" · ")
                } else { String::new() };
            }
            Txt::Res(b) => { **t = if res_b == b { String::from("Исследуется…") } else { String::from("Исследовать") }; }
            Txt::Over => { if show_over { **t = over_s.clone(); c.0 = if win { GRN } else { RED }; } }
            Txt::OScores | Txt::MScores => { **t = scores_s.clone(); }
            Txt::DiffT(d) => { c.0 = if mode.diff == d { GOLD } else { INK }; }
            _ => {}
        }
    }
    for (tb, mut bg) in &mut q_tbox {
        let lv = tech_lv(s, tb.b as usize);
        bg.0 = if lv >= tb.l + 1 { ON_GRN } else if lv == tb.l { ON_AMBER } else { OFF };
    }

    // Схемы: перестройка списка при изменении.
    if !show_schem { *schem_sig = String::new(); }
    if show_schem {
        let arr = s["schems"].as_array().cloned().unwrap_or_default();
        let sig = format!("{}:{:?}", arr.len(), arr.iter().map(|sc| sc["name"].as_str().unwrap_or("?").to_string()).collect::<Vec<_>>());
        if *schem_sig != sig {
            *schem_sig = sig;
            for e in &q_rows { commands.entity(e).despawn(); }
            if let Ok(list) = q_list.single() {
                commands.entity(list).with_children(|p| {
                    if arr.is_empty() {
                        p.spawn((SchemRow, Text::new("Пока нет схем."), TextFont { font: FontSource::Handle(h.font.clone()), font_size: FontSize::Px(11.0), ..default() }, TextColor(DIM)));
                    }
                    for (i, sc) in arr.iter().enumerate() {
                        p.spawn((SchemRow, Node { flex_direction: FlexDirection::Column, margin: UiRect::all(Val::Px(3.0)),
                            padding: UiRect::all(Val::Px(6.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                            BackgroundColor(OFF), BorderColor::all(BTN_BD))).with_children(|q| {
                            q.spawn((Text::new(format!("{}  {}x{}", sc["name"].as_str().unwrap_or("Схема"),
                                sc["w"].as_u64().unwrap_or(0), sc["h"].as_u64().unwrap_or(0))),
                                TextFont { font: FontSource::Handle(h.font.clone()), font_size: FontSize::Px(11.0), ..default() }, TextColor(INK)));
                            q.spawn((Text::new(format!("{} построек · {} линий",
                                sc["items"].as_array().map(|a| a.len()).unwrap_or(0),
                                sc["links"].as_array().map(|a| a.len()).unwrap_or(0))),
                                TextFont { font: FontSource::Handle(h.font.clone()), font_size: FontSize::Px(10.0), ..default() }, TextColor(DIM)));
                            q.spawn((Button, UiBtn::SchemPlace(i),
                                Node { width: Val::Px(440.0), height: Val::Px(26.0), justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), ..default() },
                                BackgroundColor(BTN), BorderColor::all(BTN_BD), observe(on_btn)))
                                .with_children(|w| { w.spawn((Text::new("Развернуть"), TextFont { font: FontSource::Handle(h.font.clone()), font_size: FontSize::Px(10.0), ..default() }, TextColor(INK))); });
                            q.spawn((Button, UiBtn::SchemDel(i),
                                Node { width: Val::Px(440.0), height: Val::Px(22.0), justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.0)), margin: UiRect::all(Val::Px(2.0)), ..default() },
                                BackgroundColor(BTN), BorderColor::all(BTN_BD), observe(on_btn)))
                                .with_children(|w| { w.spawn((Text::new("Удалить"), TextFont { font: FontSource::Handle(h.font.clone()), font_size: FontSize::Px(10.0), ..default() }, TextColor(INK))); });
                        });
                    }
                });
            }
        }
    }
}
