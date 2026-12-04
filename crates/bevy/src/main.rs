//! Deep Vein Logistics — нативная версия на Bevy (Rust + wgpu/Vulkan).
//! ECS-системы оборачивают детерминированное ядро `deep-vein-sim`: ввод → команды, тик симуляции,
//! рендер мира (`render.rs`: карта текстурой, мир одним мешем, миникарта, эффекты) и UI (`ui.rs`: меню, палитра, панели).
mod render;
mod ui;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::mesh::{Mesh, Mesh2d, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::image::ImageSampler;
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::sprite_render::{ColorMaterial, MeshMaterial2d};
use deep_vein_sim::defs::*;
use deep_vein_sim::sim::Sim;
use render::{Fx, Upos};
use ui::{mini_go, over_ui, push_toast, select_build, start_game, Scores, Toasts};
use serde_json::{json, Value};

const T: f32 = 32.0;

// Шрифт HUD с кириллицей, вшит в бинарник: дефолтный шрифт Bevy 0.20 её не
// имеет (вместо букв были □). Fira Sans Regular, OFL 1.1, mozilla/Fira.
const HUD_FONT: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");

#[derive(Resource)]
struct SimRes(Sim);
#[derive(Resource)]
struct View2 { x: f32, y: f32, zoom: f32 } // мир в пикселях, y вниз (как в симуляции)
#[derive(Resource)]
struct Mode {
    kind: u8, build: i32, sel_bld: u32, sel_units: Vec<u32>, drag: Option<(f32, f32)>, paused: bool, mouse: (f32, f32), over: bool,
    dir: u8, screen: u8, diff: u8, speed: u8, // dir — поворот госта (R); screen: 0 меню, 1 игра
    tech_open: bool, schem_open: bool, help_open: bool, placing_schem: i32, logi_src: Vec<u32>,
}
#[derive(Resource)]
struct Snap { s: Value, bytes: Vec<u8>, t: f32, acc: f32, ui: f32 }
#[derive(Resource)]
struct Handles { world: Handle<Mesh>, map: Handle<Image>, light: Handle<Image>, mini: Handle<Image>, font: Handle<bevy::text::Font> }

fn main() {
    // Камера стартует с Ядром игрока в центре (окно 1600x900, zoom 1),
    // а не в фиксированной точке — иначе первый кадр смотрит в темноту.
    let sim = Sim::new(1, 1);
    let (ccx, ccy) = sim.core_pos(TEAM_PLAYER);
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "Deep Vein Logistics — Глубинная Жила".into(), resolution: (1600, 900).into(), ..default() }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.012, 0.016, 0.028)))
        .insert_resource(SimRes(sim))
        .insert_resource(View2 { x: ccx * T - 800.0, y: ccy * T - 450.0, zoom: 1.0 })
        .insert_resource(Mode { kind: 0, build: -1, sel_bld: 0, sel_units: Vec::new(), drag: None, paused: false, mouse: (0.0, 0.0), over: false, dir: 0, screen: 0, diff: 1, speed: 1, tech_open: false, schem_open: false, help_open: false, placing_schem: -1, logi_src: Vec::new() })
        .insert_resource(Snap { s: Value::Null, bytes: Vec::new(), t: 0.0, acc: 0.0, ui: 0.0 })
        .insert_resource(Fx::default())
        .insert_resource(Upos::default())
        .insert_resource(Toasts::default())
        .insert_resource(Scores::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (input_system, sim_system, render::map_system, render::mesh_system, ui::ui_tick, ui::ui_sel, ui::ui_modal))
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<ColorMaterial>>, mut images: ResMut<Assets<Image>>, mut fonts: ResMut<Assets<bevy::text::Font>>) {
    commands.spawn(Camera2d::default());
    let n = (MAP_W * MAP_H) as usize;
    let aw = MAP_W as u32 * 8;
    let mut img = Image::new(
        Extent3d { width: aw, height: aw, depth_or_array_layers: 1 },
        TextureDimension::D2, vec![0u8; (aw * aw) as usize * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    let map = images.add(img);
    let lw = MAP_W as u32 * 2;
    let mut light_img = Image::new(
        Extent3d { width: lw, height: lw, depth_or_array_layers: 1 },
        TextureDimension::D2, vec![0u8; (lw * lw) as usize * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    light_img.sampler = ImageSampler::linear();
    let light = images.add(light_img);
    commands.spawn((
        Sprite { image: light.clone(), custom_size: Some(Vec2::new(MAP_W as f32 * T, MAP_H as f32 * T)), ..default() },
        Transform::from_xyz(MAP_W as f32 * T * 0.5, -(MAP_H as f32 * T) * 0.5, 5.0),
    ));
    commands.spawn((
        Sprite { image: map.clone(), custom_size: Some(Vec2::new(MAP_W as f32 * T, MAP_H as f32 * T)), ..default() },
        Transform::from_xyz(MAP_W as f32 * T * 0.5, -(MAP_H as f32 * T) * 0.5, -10.0),
    ));
    let world = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
    commands.spawn((Mesh2d(world.clone()), MeshMaterial2d(materials.add(ColorMaterial::from_color(Color::WHITE))), Transform::default(), NoFrustumCulling));
    let mut mini_img = Image::new(
        Extent3d { width: MAP_W as u32, height: MAP_H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2, vec![0u8; n * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    mini_img.sampler = ImageSampler::nearest();
    let mini = images.add(mini_img);
    let hud_font = fonts.add(bevy::text::Font::from_bytes(HUD_FONT.to_vec()));
    commands.insert_resource(Handles { world, map, light, mini: mini.clone(), font: hud_font.clone() });
    ui::spawn_ui(&mut commands, hud_font, mini, &mut images);
}

fn sim_system(time: Res<Time>, mut sim: ResMut<SimRes>, mut snap: ResMut<Snap>, mut mode: ResMut<Mode>, mut toasts: ResMut<Toasts>, mut scores: ResMut<Scores>) {
    if mode.screen == 0 { return; }
    let dt = time.delta_secs();
    if !mode.paused && !mode.over {
        snap.acc += dt * mode.speed as f32;
        let mut steps = (snap.acc * 60.0) as u32;
        if steps > 6 { steps = 6; snap.acc = 0.0; } else if steps > 0 { snap.acc -= steps as f32 / 60.0; }
        for _ in 0..steps { sim.0.tick(); }
    }
    snap.t += dt; snap.ui += dt;
    if snap.t >= 0.1 {
        snap.t = 0.0;
        let s = sim.0.snapshot();
        if let Some(arr) = s["toasts"].as_array() {
            for t in arr { if let Some(x) = t.as_str() { push_toast(&mut toasts, x.to_string()); } }
        }
        if s["over"].as_u64().unwrap_or(0) != 0 && !mode.over { mode.over = true; scores.saved = false; }
        // Чистка выбора от погибших.
        if let Some(units) = s["units"].as_array() {
            mode.sel_units.retain(|id| units.iter().any(|u| u[0].as_u64().unwrap_or(u32::MAX as u64) as u32 == *id));
        }
        if mode.sel_bld != 0 && !s["blds"].as_array().map(|a| a.iter().any(|b| b[0].as_u64().unwrap_or(u32::MAX as u64) as u32 == mode.sel_bld)).unwrap_or(false) {
            mode.sel_bld = 0;
        }
        if let Some(blds) = s["blds"].as_array() {
            mode.logi_src.retain(|id| blds.iter().any(|b| b[0].as_u64().unwrap_or(u32::MAX as u64) as u32 == *id));
        }
        snap.s = s; snap.bytes = sim.0.map_bytes();
    }
}

#[allow(clippy::too_many_arguments)]
fn input_system(
    keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mut wheel: MessageReader<MouseWheel>, mut motion: MessageReader<MouseMotion>,
    windows: Query<&Window>, time: Res<Time>, mut sim: ResMut<SimRes>, mut view: ResMut<View2>, mut mode: ResMut<Mode>, mut cam: Query<&mut Transform, With<Camera>>,
    mut snap: ResMut<Snap>, mut toasts: ResMut<Toasts>, mut fx: ResMut<Fx>, mut upos: ResMut<Upos>,
) {
    let Ok(win) = windows.single() else { return };
    let (vw, vh) = (win.width(), win.height());
    let dt = time.delta_secs();
    let (sx, sy) = win.cursor_position().map(|c| (c.x, c.y)).unwrap_or((-1.0, -1.0));
    if mode.over {
        if keys.just_pressed(KeyCode::KeyR) {
            start_game(&mut sim, &mut view, &mut mode, &mut snap, &mut fx, &mut upos, &mut toasts, (time.elapsed_secs() * 1000.0) as u32 + 1, vw, vh);
        }
        return;
    }
    if mode.screen == 0 { return; }
    let sp = 900.0 / view.zoom;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { view.y -= sp * dt; }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { view.y += sp * dt; }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) { view.x -= sp * dt; }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { view.x += sp * dt; }
    for ev in motion.read() { if mouse.pressed(MouseButton::Middle) { view.x -= ev.delta.x / view.zoom; view.y -= ev.delta.y / view.zoom; } }
    for ev in wheel.read() { let old = view.zoom; view.zoom = (view.zoom * if ev.y > 0.0 { 1.12 } else { 0.89 }).clamp(0.32, 2.4); let _ = old; }
    // На далёком зуме видимая область шире карты — max ниже min быть не должен (clamp паникует).
    let max_x = (MAP_W as f32 * T - vw / view.zoom + 60.0).max(-60.0);
    let max_y = (MAP_H as f32 * T - vh / view.zoom + 60.0).max(-60.0);
    view.x = view.x.clamp(-60.0, max_x);
    view.y = view.y.clamp(-60.0, max_y);
    if let Some(c) = win.cursor_position() { mode.mouse = (view.x + (c.x - vw * 0.5) / view.zoom, view.y + (c.y - vh * 0.5) / view.zoom); }
    // Тряска камеры от взрывов: детерминированное «случайное» смещение от shake (см. render::Fx).
    if let Ok(mut t) = cam.single_mut() {
        // Camera2d смотрит в ЦЕНТР вида, а view хранит левый верхний угол:
        // translation = угол + пол-экрана в мировых единицах. Scale камеры —
        // обратный зум (больше scale = видно больше).
        let zs = 1.0 / view.zoom;
        let sh = fx.shake * fx.shake * 14.0;
        let et = time.elapsed_secs();
        t.translation = Vec3::new(
            view.x + vw * 0.5 * zs + (et * 131.7).sin() * 0.5 * sh,
            -(view.y + vh * 0.5 * zs) - (et * 97.3).cos() * 0.5 * sh,
            0.0,
        );
        t.scale = Vec3::splat(zs);
    }
    let (mx, my) = mode.mouse; let (tx, ty) = ((mx / T).floor() as i32, (my / T).floor() as i32);
    let blocked = over_ui(sx, sy, vw, vh, &mode, &snap.s);

    if keys.just_pressed(KeyCode::Space) { mode.paused = !mode.paused; }
    if keys.just_pressed(KeyCode::Escape) {
        if mode.tech_open || mode.schem_open || mode.help_open { mode.tech_open = false; mode.schem_open = false; mode.help_open = false; }
        else if mode.kind != 0 || mode.build >= 0 || mode.placing_schem >= 0 { mode.kind = 0; mode.build = -1; mode.placing_schem = -1; }
        else if !mode.sel_units.is_empty() || mode.sel_bld != 0 || !mode.logi_src.is_empty() { mode.sel_units.clear(); mode.sel_bld = 0; mode.logi_src.clear(); }
        else { mode.paused = !mode.paused; }
    }
    if keys.just_pressed(KeyCode::F1) { mode.help_open = !mode.help_open; }
    if !mode.paused {
        if keys.just_pressed(KeyCode::KeyH) { let (cx, cy) = sim.0.core_pos(TEAM_PLAYER); view.x = cx * T - vw / view.zoom * 0.5; view.y = cy * T - vh / view.zoom * 0.5; }
        if keys.just_pressed(KeyCode::KeyT) { mode.tech_open = !mode.tech_open; mode.schem_open = false; }
        if keys.just_pressed(KeyCode::KeyE) { mode.schem_open = !mode.schem_open; mode.tech_open = false; }
        if keys.just_pressed(KeyCode::KeyF) { mode.speed = if mode.speed == 1 { 2 } else { 1 }; }
        if keys.just_pressed(KeyCode::KeyR) { mode.dir = (mode.dir + 1) % 8; }
        if keys.just_pressed(KeyCode::KeyB) { mode.kind = if mode.kind == 1 { 0 } else { 1 }; mode.build = -1; mode.placing_schem = -1; }
        if keys.just_pressed(KeyCode::KeyC) { mode.kind = if mode.kind == 2 { 0 } else { 2 }; mode.build = -1; mode.placing_schem = -1; }
        if keys.just_pressed(KeyCode::KeyV) { select_build(if sim.0.tech[1] >= 2 { 12 } else { 11 }, &sim.0.tech, &mut mode, &mut toasts); }
        if keys.just_pressed(KeyCode::KeyG) { mode.kind = if mode.kind == 4 { 0 } else { 4 }; mode.build = -1; mode.placing_schem = -1; mode.schem_open = false; }
        if keys.just_pressed(KeyCode::KeyQ) {
            let pick = sim.0.buildings.values().find(|b| b.team == TEAM_PLAYER && tx >= b.tx && tx < b.tx + b.size && ty >= b.ty && ty < b.ty + b.size);
            match pick {
                Some(b) if (b.kind as usize) < B_COUNT && BDEFS[b.kind as usize].buildable => select_build(b.kind as i32, &sim.0.tech, &mut mode, &mut toasts),
                _ => push_toast(&mut toasts, String::from("Пипетка: наведите на свою постройку")),
            }
        }
        if keys.just_pressed(KeyCode::KeyX) && !mode.sel_units.is_empty() {
            let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": "stop"}));
        }
        if keys.just_pressed(KeyCode::KeyL) && !mode.sel_units.is_empty() {
            let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": "lights"}));
        }
        // Постройки по клавишам из BDEFS: цифры + свободные буквы (X — стоп при выборе).
        let mut bk: Option<char> = None;
        for (d, ch) in [(KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'), (KeyCode::Digit5, '5'),
            (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'), (KeyCode::Digit0, '0'),
            (KeyCode::KeyZ, 'Z'), (KeyCode::KeyJ, 'J'), (KeyCode::KeyK, 'K'), (KeyCode::KeyU, 'U'), (KeyCode::KeyO, 'O'),
            (KeyCode::KeyP, 'P'), (KeyCode::KeyI, 'I'), (KeyCode::KeyY, 'Y'), (KeyCode::KeyN, 'N')] {
            if keys.just_pressed(d) { bk = Some(ch); }
        }
        if keys.just_pressed(KeyCode::KeyX) && mode.sel_units.is_empty() { bk = Some('X'); }
        if let Some(ch) = bk {
            if let Some(k) = (0..B_COUNT).find(|k| BDEFS[*k].key.to_uppercase() == ch.to_string()) {
                select_build(k as i32, &sim.0.tech, &mut mode, &mut toasts);
            }
        }
    }
    // Краевой пан (как в вебе): не на паузе и не над интерфейсом.
    if !mode.paused && !blocked && sx >= 0.0 {
        let (mut dx, mut dy): (f32, f32) = (0.0, 0.0);
        if sx < 12.0 { dx -= 1.0; } if sx > vw - 12.0 { dx += 1.0; }
        if sy < 12.0 { dy -= 1.0; } if sy > vh - 12.0 { dy += 1.0; }
        if dx != 0.0 || dy != 0.0 {
            let l = (dx * dx + dy * dy).sqrt();
            view.x += dx / l * 900.0 / view.zoom * dt; view.y += dy / l * 900.0 / view.zoom * dt;
        }
    }

    if mouse.just_pressed(MouseButton::Left) {
        if mode.screen == 1 && !mode.over && mini_go(sx, sy, vw, vh, &mut view) {
            // Клик по миникарте — центрирование камеры.
        } else if blocked {
            // Клик по интерфейсу — мир не трогаем.
        } else if mode.placing_schem >= 0 {
            if let Some(sc) = snap.s["schems"].as_array().and_then(|a| a.get(mode.placing_schem as usize)) {
                let (w, h) = (sc["w"].as_i64().unwrap_or(1) as i32, sc["h"].as_i64().unwrap_or(1) as i32);
                let r = sim.0.command(&json!({"t": "schem_place", "i": mode.placing_schem, "x": tx - w / 2, "y": ty - h / 2}));
                if r["ok"].as_bool().unwrap_or(false) {
                    push_toast(&mut toasts, format!("Схема развёрнута: {} построек", r["d"]["n"].as_u64().unwrap_or(0)));
                } else {
                    push_toast(&mut toasts, r["e"].as_str().unwrap_or("Нельзя").to_string());
                }
            }
        } else if mode.kind == 3 && mode.build >= 0 {
            let sz = if (mode.build as usize) < B_COUNT { BDEFS[mode.build as usize].size } else { 1 };
            let r = sim.0.command(&json!({"t": "place", "k": mode.build, "x": tx - (sz - 1) / 2, "y": ty - (sz - 1) / 2, "d": mode.dir}));
            if !r["ok"].as_bool().unwrap_or(false) { push_toast(&mut toasts, r["e"].as_str().unwrap_or("Нельзя").to_string()); }
            else if mode.build == 15 { mode.dir = (mode.dir + 1) % 8; }
        } else {
            mode.drag = Some((mx, my));
        }
    }
    if mouse.just_released(MouseButton::Left) {
        if let Some((x0, y0)) = mode.drag.take() {
            let (ax, bx) = (x0.min(mx), x0.max(mx)); let (ay, by) = (y0.min(my), y0.max(my));
            let (t0x, t0y, t1x, t1y) = ((ax / T).floor() as i32, (ay / T).floor() as i32, (bx / T).floor() as i32, (by / T).floor() as i32);
            let dragged = (mx - x0).abs() + (my - y0).abs() > 10.0;
            match mode.kind {
                1 => { let _ = sim.0.command(&json!({"t": "dig", "x0": t0x, "y0": t0y, "x1": t1x, "y1": t1y, "on": true})); }
                2 => {
                    if dragged {
                        // Рамка в логистике выбирает несколько источников.
                        mode.logi_src = sim.0.buildings.values()
                            .filter(|b| b.team == TEAM_PLAYER && b.tx + b.size > t0x && b.tx <= t1x && b.ty + b.size > t0y && b.ty <= t1y)
                            .map(|b| b.id).collect();
                        mode.sel_bld = 0;
                    } else {
                        let b = sim.0.buildings.values().find(|b| b.team == TEAM_PLAYER && tx >= b.tx && tx < b.tx + b.size && ty >= b.ty && ty < b.ty + b.size).map(|b| b.id);
                        if let Some(id) = b {
                            if !mode.logi_src.is_empty() && !mode.logi_src.contains(&id) {
                                let _ = sim.0.command(&json!({"t": "line", "s": mode.logi_src.clone(), "d": id, "tier": 1}));
                                mode.logi_src.clear();
                            } else {
                                mode.logi_src = vec![id];
                            }
                        }
                    }
                }
                4 => {
                    let n = snap.s["schems"].as_array().map(|a| a.len()).unwrap_or(0);
                    let r = sim.0.command(&json!({"t": "schem_save", "name": format!("Схема {}", n + 1), "x0": t0x, "y0": t0y, "x1": t1x, "y1": t1y}));
                    if r["ok"].as_bool().unwrap_or(false) { push_toast(&mut toasts, String::from("Схема сохранена")); mode.schem_open = true; }
                    else { push_toast(&mut toasts, r["e"].as_str().unwrap_or("Нет построек").to_string()); }
                    mode.kind = 0;
                }
                _ => {
                    if dragged {
                        mode.sel_units = sim.0.units.values()
                            .filter(|u| u.team == TEAM_PLAYER && u.x >= ax / T && u.x <= bx / T && u.y >= ay / T && u.y <= by / T)
                            .map(|u| u.id).collect();
                        mode.sel_bld = 0;
                    } else if !blocked {
                        let best = sim.0.units.values().filter(|u| u.team == TEAM_PLAYER).min_by(|a, b| {
                            ((a.x * T - mx).powi(2) + (a.y * T - my).powi(2)).partial_cmp(&((b.x * T - mx).powi(2) + (b.y * T - my).powi(2))).unwrap_or(std::cmp::Ordering::Equal)
                        });
                        if best.map(|u| (u.x * T - mx).hypot(u.y * T - my) < 22.0).unwrap_or(false) {
                            mode.sel_units = vec![best.unwrap().id];
                            mode.sel_bld = 0;
                        } else {
                            mode.sel_bld = sim.0.buildings.values().find(|b| b.team == TEAM_PLAYER && tx >= b.tx && tx < b.tx + b.size && ty >= b.ty && ty < b.ty + b.size).map(|b| b.id).unwrap_or(0);
                            mode.sel_units.clear();
                        }
                    }
                }
            }
        }
    }
    if mouse.just_pressed(MouseButton::Right) && !blocked {
        if mode.kind != 0 || mode.build >= 0 || mode.placing_schem >= 0 { mode.kind = 0; mode.build = -1; mode.placing_schem = -1; }
        else if !mode.sel_units.is_empty() {
            let k = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) { "move" } else { "attack" };
            let _ = sim.0.command(&json!({"t": "order", "u": mode.sel_units.clone(), "k": k, "x": mx / T, "y": my / T}));
        }
        else if mode.sel_bld != 0 { let _ = sim.0.command(&json!({"t": "demolish", "id": mode.sel_bld})); mode.sel_bld = 0; }
    }
}
