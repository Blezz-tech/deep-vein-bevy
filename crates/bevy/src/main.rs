//! Deep Vein Logistics — нативная версия на Bevy (Rust + wgpu/Vulkan).
//! ECS-системы оборачивают детерминированное ядро `deep-vein-sim`: ввод → команды, тик симуляции,
//! рендер мира (`render.rs`: карта текстурой, мир одним мешем, миникарта, эффекты) и HUD.
mod render;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::mesh::{Mesh, Mesh2d, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::sprite_render::{ColorMaterial, MeshMaterial2d};
use deep_vein_sim::defs::*;
use deep_vein_sim::sim::Sim;
use render::{Fx, Upos};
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
    kind: u8, build: i32, sel_bld: u32, sel_unit: u32, drag: Option<(f32, f32)>, paused: bool, mouse: (f32, f32), over: bool,
    dir: u8, err: String, err_t: f32, // dir — поворот госта (R), err — последняя ошибка команд
}
#[derive(Resource)]
struct Snap { s: Value, bytes: Vec<u8>, t: f32, acc: f32, ui: f32 }
#[derive(Resource)]
struct Handles { world: Handle<Mesh>, map: Handle<Image>, mini: Handle<Image>, hud: Entity }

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
        .insert_resource(SimRes(sim))
        .insert_resource(View2 { x: ccx * T - 800.0, y: ccy * T - 450.0, zoom: 1.0 })
        .insert_resource(Mode { kind: 0, build: -1, sel_bld: 0, sel_unit: 0, drag: None, paused: false, mouse: (0.0, 0.0), over: false, dir: 0, err: String::new(), err_t: 0.0 })
        .insert_resource(Snap { s: Value::Null, bytes: Vec::new(), t: 0.0, acc: 0.0, ui: 0.0 })
        .insert_resource(Fx::default())
        .insert_resource(Upos::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (input_system, sim_system, render::map_system, render::mesh_system, hud_system))
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<ColorMaterial>>, mut images: ResMut<Assets<Image>>, mut fonts: ResMut<Assets<bevy::text::Font>>) {
    commands.spawn(Camera2d::default());
    let n = (MAP_W * MAP_H) as usize;
    let img = Image::new(
        Extent3d { width: MAP_W as u32, height: MAP_H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2, vec![0u8; n * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    let map = images.add(img);
    commands.spawn((
        Sprite { image: map.clone(), custom_size: Some(Vec2::new(MAP_W as f32 * T, MAP_H as f32 * T)), ..default() },
        Transform::from_xyz(MAP_W as f32 * T * 0.5, -(MAP_H as f32 * T) * 0.5, -10.0),
    ));
    let world = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
    commands.spawn((Mesh2d(world.clone()), MeshMaterial2d(materials.add(ColorMaterial::from_color(Color::WHITE))), Transform::default(), NoFrustumCulling));
    let mini = images.add(Image::new(
        Extent3d { width: MAP_W as u32, height: MAP_H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2, vec![0u8; n * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    ));
    commands.spawn((ImageNode::new(mini.clone()), Node { position_type: PositionType::Absolute, right: Val::Px(12.0), bottom: Val::Px(12.0), width: Val::Px(180.0), height: Val::Px(180.0), ..default() }));
    let hud_font = fonts.add(bevy::text::Font::from_bytes(HUD_FONT.to_vec()));
    let hud = commands.spawn((
        Text::new(""), TextFont { font: bevy::text::FontSource::Handle(hud_font), font_size: bevy::text::FontSize::Px(15.0), ..default() }, TextColor(Color::srgb(0.95, 0.9, 0.8)),
        Node { position_type: PositionType::Absolute, top: Val::Px(8.0), left: Val::Px(10.0), ..default() },
    )).id();
    commands.insert_resource(Handles { world, map, mini, hud });
}

fn sim_system(time: Res<Time>, mut sim: ResMut<SimRes>, mut snap: ResMut<Snap>, mut mode: ResMut<Mode>) {
    let dt = time.delta_secs();
    if !mode.paused && !mode.over {
        snap.acc += dt;
        let steps = (snap.acc * 60.0) as u32;
        if steps > 0 { snap.acc -= steps as f32 / 60.0; for _ in 0..steps.min(6) { sim.0.tick(); } }
    }
    snap.t += dt; snap.ui += dt;
    if snap.t >= 0.1 {
        snap.t = 0.0;
        let s = sim.0.snapshot();
        if s["over"].as_u64().unwrap_or(0) != 0 { mode.over = true; }
        snap.s = s; snap.bytes = sim.0.map_bytes();
    }
}

fn input_system(
    keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mut wheel: MessageReader<MouseWheel>, mut motion: MessageReader<MouseMotion>,
    windows: Query<&Window>, time: Res<Time>, mut sim: ResMut<SimRes>, mut view: ResMut<View2>, mut mode: ResMut<Mode>, mut cam: Query<&mut Transform, With<Camera>>,
    fx: Res<Fx>,
) {
    let Ok(win) = windows.single() else { return };
    let (vw, vh) = (win.width(), win.height());
    let dt = time.delta_secs();
    if mode.err_t > 0.0 { mode.err_t -= dt; if mode.err_t <= 0.0 { mode.err.clear(); } }
    if mode.over { if keys.just_pressed(KeyCode::KeyR) { *sim = SimRes(Sim::new((time.elapsed_secs() * 1000.0) as u32 + 1, 1)); let (cx, cy) = sim.0.core_pos(TEAM_PLAYER); view.x = cx * T - vw / view.zoom * 0.5; view.y = cy * T - vh / view.zoom * 0.5; mode.over = false; } return; }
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
        let sh = fx.shake * fx.shake * 14.0;
        let et = time.elapsed_secs();
        t.translation = Vec3::new(view.x + (et * 131.7).sin() * 0.5 * sh, -(view.y + (et * 97.3).cos() * 0.5 * sh), 0.0);
        t.scale = Vec3::splat(view.zoom);
    }
    let (mx, my) = mode.mouse; let (tx, ty) = ((mx / T).floor() as i32, (my / T).floor() as i32);

    if keys.just_pressed(KeyCode::Space) { mode.paused = !mode.paused; }
    if keys.just_pressed(KeyCode::KeyH) { let (cx, cy) = sim.0.core_pos(TEAM_PLAYER); view.x = cx * T - vw / view.zoom * 0.5; view.y = cy * T - vh / view.zoom * 0.5; }
    if keys.just_pressed(KeyCode::KeyB) { mode.kind = if mode.kind == 1 { 0 } else { 1 }; mode.build = -1; }
    if keys.just_pressed(KeyCode::KeyC) { mode.kind = if mode.kind == 2 { 0 } else { 2 }; mode.build = -1; }
    if keys.just_pressed(KeyCode::KeyV) { mode.kind = 3; mode.build = if sim.0.tech[1] >= 2 { 12 } else { 11 }; }
    if keys.just_pressed(KeyCode::KeyR) { mode.dir = (mode.dir + 1) % 8; }
    if keys.just_pressed(KeyCode::Escape) { if mode.kind != 0 || mode.build >= 0 { mode.kind = 0; mode.build = -1; } else { mode.paused = !mode.paused; } }
    if keys.just_pressed(KeyCode::KeyX) && mode.sel_unit != 0 { sim.0.command(&json!({"t":"order","u":[mode.sel_unit],"k":"stop"})); }
    if keys.just_pressed(KeyCode::KeyL) && mode.sel_unit != 0 { sim.0.command(&json!({"t":"order","u":[mode.sel_unit],"k":"lights"})); }
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0];
    for (k, d) in digits.iter().enumerate() {
        if keys.just_pressed(*d) { mode.kind = 3; mode.build = [1, 2, 8, 11, 14, 16, 5, 19, 7, 6][k]; }
    }
    // исследования: Z — горное дело, U — энергетика, I — война
    if keys.just_pressed(KeyCode::KeyZ) { sim.0.set_research(0); }
    if keys.just_pressed(KeyCode::KeyU) { sim.0.set_research(1); }
    if keys.just_pressed(KeyCode::KeyI) { sim.0.set_research(2); }
    // производство: T — багги, Y — танк, P — шагоход, O — крот, G — дроид
    if mode.sel_bld != 0 {
        for (kc, u) in [(KeyCode::KeyT, 1), (KeyCode::KeyY, 2), (KeyCode::KeyP, 3), (KeyCode::KeyO, 4), (KeyCode::KeyG, 0)] {
            if keys.just_pressed(kc) { let _ = sim.0.command(&json!({"t":"produce","id":mode.sel_bld,"u":u})); }
        }
    }

    if mouse.just_pressed(MouseButton::Left) {
        if mode.kind == 3 && mode.build >= 0 {
            let sz = if (mode.build as usize) < B_COUNT { BDEFS[mode.build as usize].size } else { 1 };
            let r = sim.0.command(&json!({"t":"place","k":mode.build,"x":tx - (sz - 1) / 2,"y":ty - (sz - 1) / 2,"d":mode.dir}));
            if !r["ok"].as_bool().unwrap_or(false) { mode.err = r["e"].as_str().unwrap_or("Нельзя").to_string(); mode.err_t = 3.0; }
            else if mode.build == 15 { mode.dir = (mode.dir + 1) % 8; }
        } else { mode.drag = Some((mx, my)); }
    }
    if mouse.just_released(MouseButton::Left) {
        if let Some((x0, y0)) = mode.drag.take() {
            let (ax, bx) = (x0.min(mx), x0.max(mx)); let (ay, by) = (y0.min(my), y0.max(my));
            let (t0x, t0y, t1x, t1y) = ((ax / T).floor() as i32, (ay / T).floor() as i32, (bx / T).floor() as i32, (by / T).floor() as i32);
            let dragged = (mx - x0).abs() + (my - y0).abs() > 10.0;
            match mode.kind {
                1 => { let _ = sim.0.command(&json!({"t":"dig","x0":t0x,"y0":t0y,"x1":t1x,"y1":t1y,"on":true})); }
                2 => {
                    if dragged { mode.sel_bld = 0; }
                    else {
                        // логистика: клик по источнику, затем по приёмнику
                        let b = sim.0.buildings.values().find(|b| b.team == TEAM_PLAYER && (mx / T) >= b.tx as f32 && (mx / T) <= (b.tx + b.size) as f32 && (my / T) >= b.ty as f32 && (my / T) <= (b.ty + b.size) as f32).map(|b| b.id);
                        if let Some(id) = b {
                            if mode.sel_bld != 0 && mode.sel_bld != id { let _ = sim.0.command(&json!({"t":"line","s":[mode.sel_bld],"d":id,"tier":1})); mode.sel_bld = 0; }
                            else { mode.sel_bld = id; }
                        }
                    }
                }
                _ => {
                    if !dragged {
                        mode.sel_unit = sim.0.units.values().filter(|u| u.team == TEAM_PLAYER).min_by(|a, b| ((a.x * T - mx).powi(2) + (a.y * T - my).powi(2)).partial_cmp(&((b.x * T - mx).powi(2) + (b.y * T - my).powi(2))).unwrap_or(std::cmp::Ordering::Equal)).filter(|u| (u.x * T - mx).hypot(u.y * T - my) < 22.0).map(|u| u.id).unwrap_or(0);
                        mode.sel_bld = sim.0.buildings.values().find(|b| b.team == TEAM_PLAYER && (mx / T) >= b.tx as f32 && (mx / T) <= (b.tx + b.size) as f32 && (my / T) >= b.ty as f32 && (my / T) <= (b.ty + b.size) as f32).map(|b| b.id).unwrap_or(0);
                    }
                }
            }
        }
    }
    if mouse.just_pressed(MouseButton::Right) {
        if mode.kind != 0 || mode.build >= 0 { mode.kind = 0; mode.build = -1; }
        else if mode.sel_unit != 0 { let _ = sim.0.command(&json!({"t":"order","u":[mode.sel_unit],"k":"attack","x":mx / T,"y":my / T})); }
        else if mode.sel_bld != 0 { let _ = sim.0.command(&json!({"t":"demolish","id":mode.sel_bld})); mode.sel_bld = 0; }
    }
}

fn hud_system(snap: Res<Snap>, mode: Res<Mode>, h: Res<Handles>, mut texts: Query<&mut Text>) {
    if snap.s.is_null() || snap.ui < 0.2 { return; }
    let s = &snap.s; let stock = s["stock"].as_array().cloned().unwrap_or_default();
    let get = |i: usize| stock.get(i).and_then(|v| v.as_u64()).unwrap_or(0);
    let mut t = format!(
        "DEEP VEIN LOGISTICS   слитки {} | сталь {} | медь {} | чипы {} | патроны {} | топливо {} | уголь {}\nэнергия {}/{} кВт   дроиды {}   армия {}   фаза {}   счёт {}\n",
        get(5), get(7), get(6), get(8), get(9), get(10), get(1),
        s["power"]["gen"].as_f64().unwrap_or(0.0).round(), s["power"]["dem"].as_f64().unwrap_or(0.0).round(), s["droids"], s["army"], s["phase"].as_u64().unwrap_or(0) + 1, s["score"],
    );
    let m = match mode.kind { 1 => "БУРЕНИЕ: тяните ЛКМ по породе", 2 => "ЛОГИСТИКА: клик по источнику → клик по приёмнику", 3 => "СТРОЙКА: ЛКМ — поставить, ПКМ — отмена", _ => "1 бур 2 плавильня 3 генератор 4 ЛЭП 5 лампа 6 турель 7 оружейный 8 склад 9 терминал 0 цех | B C V | Z/U/I — исследования | T Y P O G — производство" };
    t.push_str(m);
    if mode.err_t > 0.0 { t.push_str(&format!("\n{}", mode.err)); }
    if mode.paused { t.push_str("\nПАУЗА [Space]"); }
    if mode.over { t.push_str(if s["over"].as_u64().unwrap_or(0) == 1 { "\nПОБЕДА! [R] — новая игра" } else { "\nПОРАЖЕНИЕ [R] — новая игра" }); }
    if let Ok(mut text) = texts.get_mut(h.hud) { **text = t; }
}
