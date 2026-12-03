//! Deep Vein Logistics — нативная версия на Bevy (Rust + wgpu/Vulkan).
//! ECS-системы оборачивают детерминированное ядро `deep-vein-sim`: ввод → команды, тик симуляции,
//! рендер мира одним мешем (GPU instancing-подобная отрисовка квадов), карта света — текстурой.
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::mesh::{Indices, Mesh, Mesh2d, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::sprite_render::{ColorMaterial, MeshMaterial2d};
use deep_vein_sim::defs::*;
use deep_vein_sim::sim::Sim;
use serde_json::{json, Value};

const T: f32 = 32.0;
const SIZE: [f32; 11] = [3.0, 1.0, 2.0, 2.0, 2.0, 2.0, 3.0, 2.0, 2.0, 2.0, 3.0];
const BCOL: [[f32; 3]; 11] = [
    [0.22, 0.74, 0.97], [0.96, 0.62, 0.04], [0.98, 0.57, 0.24], [0.13, 0.83, 0.93], [0.80, 0.84, 0.88],
    [0.97, 0.44, 0.44], [0.29, 0.87, 0.50], [0.75, 0.52, 0.99], [0.92, 0.70, 0.03], [0.98, 0.45, 0.09], [0.65, 0.55, 0.98],
];
const ITEM_COL: [[f32; 3]; 13] = [
    [0.71, 0.33, 0.04], [0.12, 0.14, 0.18], [0.92, 0.35, 0.05], [0.40, 0.91, 0.97], [0.89, 0.91, 0.94], [0.95, 0.96, 0.97],
    [0.98, 0.57, 0.24], [0.58, 0.64, 0.72], [0.20, 0.83, 0.60], [0.94, 0.27, 0.27], [0.98, 0.80, 0.08], [0.64, 0.90, 0.21], [0.96, 0.45, 0.71],
];

// Шрифт HUD с кириллицей, вшит в бинарник: дефолтный шрифт Bevy 0.20 её не
// имеет (вместо букв были □). Fira Sans Regular, OFL 1.1, mozilla/Fira.
const HUD_FONT: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");

#[derive(Resource)]
struct SimRes(Sim);
#[derive(Resource)]
struct View2 { x: f32, y: f32, zoom: f32 } // мир в пикселях, y вниз (как в симуляции)
#[derive(Resource)]
struct Mode { kind: u8, build: i32, sel_bld: u32, sel_unit: u32, drag: Option<(f32, f32)>, paused: bool, mouse: (f32, f32), over: bool }
#[derive(Resource)]
struct Snap { s: Value, bytes: Vec<u8>, t: f32, acc: f32, ui: f32 }
#[derive(Resource)]
struct Handles { world: Handle<Mesh>, map: Handle<Image>, hud: Entity }

#[derive(Default)]
struct Quads { pos: Vec<[f32; 3]>, col: Vec<[f32; 4]>, idx: Vec<u32> }
impl Quads {
    fn quad(&mut self, p: [[f32; 2]; 4], c: [f32; 4]) {
        let b = self.pos.len() as u32;
        for q in p { self.pos.push([q[0], -q[1], 0.0]); self.col.push(c); }
        self.idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) {
        self.quad([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], c);
    }
    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: [f32; 4]) {
        self.rect(x, y, w, t, c); self.rect(x, y + h - t, w, t, c); self.rect(x, y, t, h, c); self.rect(x + w - t, y, t, h, c);
    }
    fn line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w: f32, c: [f32; 4]) {
        let d = (bx - ax).hypot(by - ay).max(0.001); let (nx, ny) = (-(by - ay) / d * w * 0.5, (bx - ax) / d * w * 0.5);
        self.quad([[ax - nx, ay - ny], [bx - nx, by - ny], [bx + nx, by + ny], [ax + nx, ay + ny]], c);
    }
}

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
        .insert_resource(Mode { kind: 0, build: -1, sel_bld: 0, sel_unit: 0, drag: None, paused: false, mouse: (0.0, 0.0), over: false })
        .insert_resource(Snap { s: Value::Null, bytes: Vec::new(), t: 0.0, acc: 0.0, ui: 0.0 })
        .add_systems(Startup, setup)
        .add_systems(Update, (input_system, sim_system, map_system, mesh_system, hud_system))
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
    let hud_font = fonts.add(bevy::text::Font::from_bytes(HUD_FONT.to_vec()));
    let hud = commands.spawn((
        Text::new(""), TextFont { font: bevy::text::FontSource::Handle(hud_font), font_size: bevy::text::FontSize::Px(15.0), ..default() }, TextColor(Color::srgb(0.95, 0.9, 0.8)),
        Node { position_type: PositionType::Absolute, top: Val::Px(8.0), left: Val::Px(10.0), ..default() },
    )).id();
    commands.insert_resource(Handles { world, map, hud });
}

fn light_at(bytes: &[u8], x: f32, y: f32) -> f32 {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    if tx < 0 || ty < 0 || tx >= MAP_W || ty >= MAP_H { return 0.0; }
    let n = (MAP_W * MAP_H) as usize;
    bytes[3 * n + ty as usize * MAP_W as usize + tx as usize] as f32 / 255.0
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

/// Карта: текстура «тайл на пиксель» с породой, рудой и светом (тени считает ядро).
fn map_system(snap: Res<Snap>, h: Res<Handles>, mut images: ResMut<Assets<Image>>) {
    if !snap.t.is_finite() || snap.bytes.is_empty() || snap.t > 0.0 { return; }
    let Some(mut img) = images.get_mut(&h.map) else { return };
    let n = (MAP_W * MAP_H) as usize; let b = &snap.bytes;
    // Bevy 0.20: у Image.data тип Option<Vec<u8>> (картинка может жить только на GPU).
    let data = img.data.as_mut().expect("map texture must have CPU-side pixels");
    for i in 0..n {
        let ex = b[2 * n + i] != 0; let l = b[3 * n + i] as f32 / 255.0; let vis = l.max(if ex { 0.05 } else { 0.0 });
        let r = b[i]; let o = b[n + i]; let hsh = ((i * 2654435761) >> 8) % 12;
        let mut c = if !ex { [0.0, 0.0, 0.0] } else if r == FLOOR { [0.25 + hsh as f32 * 0.004, 0.21 + hsh as f32 * 0.003, 0.17] }
            else if r == SHALE { [0.24, 0.21, 0.19] } else if r == GRANITE { [0.29, 0.30, 0.35] } else { [0.10, 0.08, 0.13] };
        if ex && o == ORE_LAVA { c = [1.0, 0.45, 0.1]; }
        else if ex && o > 0 {
            let oc = match o { ORE_IRON => [0.85, 0.45, 0.05], ORE_COAL => [0.05, 0.06, 0.08], ORE_COPPER => [0.95, 0.45, 0.1], ORE_CRYSTAL => [0.4, 0.9, 1.0], _ => [0.9, 0.92, 0.95] };
            if (i % 5) < 2 { c = oc; }
        }
        for k in 0..3 { data[i * 4 + k] = (c[k] * vis * 255.0) as u8; }
        data[i * 4 + 3] = 255;
    }
}

fn mesh_system(snap: Res<Snap>, h: Res<Handles>, _view: Res<View2>, mode: Res<Mode>, mut meshes: ResMut<Assets<Mesh>>) {
    if snap.s.is_null() { return; }
    let mut q = Quads::default();
    let lit = |x: f32, y: f32| -> f32 { let l = light_at(&snap.bytes, x / T, y / T); l.max(0.12) };
    let dim = |c: [f32; 3], l: f32| [c[0] * l, c[1] * l, c[2] * l, 1.0];
    let s = &snap.s;
    if let Some(arr) = s["dig"].as_array() {
        for d in arr { let i = d.as_u64().unwrap_or(0) as i32; let (x, y) = ((i % MAP_W) as f32 * T, (i / MAP_W) as f32 * T); q.frame(x + 3.0, y + 3.0, T - 6.0, T - 6.0, 2.0, [1.0, 0.55, 0.2, 0.9]); }
    }
    for l in s["lines"].as_array().unwrap_or(&vec![]) {
        let pts = l[5].as_array().unwrap(); let team = l[1].as_u64().unwrap_or(0);
        for k in (2..pts.len()).step_by(2) {
            let (ax, ay) = (pts[k - 2].as_f64().unwrap_or(0.0) as f32 * T, pts[k - 1].as_f64().unwrap_or(0.0) as f32 * T);
            let (bx, by) = (pts[k].as_f64().unwrap_or(0.0) as f32 * T, pts[k + 1].as_f64().unwrap_or(0.0) as f32 * T);
            let m = lit((ax + bx) * 0.5, (ay + by) * 0.5);
            q.line(ax, ay, bx, by, 8.0, dim(if team == 1 { [0.6, 0.15, 0.13] } else { [0.35, 0.3, 0.25] }, m));
            q.line(ax, ay, bx, by, 2.0, dim([0.96, 0.62, 0.04], m));
        }
        // ресурсы на линии
        let total = l[4].as_f64().unwrap_or(1.0) as f32;
        for it in l[6].as_array().unwrap_or(&vec![]) {
            let mut d = it[1].as_f64().unwrap_or(0.0) as f32; let mut pos = (pts[0].as_f64().unwrap_or(0.0) as f32 * T, pts[1].as_f64().unwrap_or(0.0) as f32 * T);
            for k in (2..pts.len()).step_by(2) {
                let (ax, ay) = (pts[k - 2].as_f64().unwrap_or(0.0) as f32 * T, pts[k - 1].as_f64().unwrap_or(0.0) as f32 * T);
                let (bx, by) = (pts[k].as_f64().unwrap_or(0.0) as f32 * T, pts[k + 1].as_f64().unwrap_or(0.0) as f32 * T);
                let sl = (bx - ax).hypot(by - ay);
                if d <= sl { let t = d / sl.max(0.001); pos = (ax + (bx - ax) * t, ay + (by - ay) * t); break; }
                d -= sl;
            }
            let _ = total; let ic = ITEM_COL[(it[0].as_u64().unwrap_or(0) as usize) % 13]; let m = lit(pos.0, pos.1);
            q.rect(pos.0 - 4.0, pos.1 - 3.5, 8.0, 7.0, dim(ic, m));
        }
    }
    for c in s["cables"].as_array().unwrap_or(&vec![]) {
        let (ax, ay, bx, by) = (c[0].as_f64().unwrap_or(0.0) as f32 * T, c[1].as_f64().unwrap_or(0.0) as f32 * T, c[2].as_f64().unwrap_or(0.0) as f32 * T, c[3].as_f64().unwrap_or(0.0) as f32 * T);
        let hot = c[7].as_f64().unwrap_or(0.0); let siph = c[8].as_u64().unwrap_or(0) == 1; let m = lit((ax + bx) * 0.5, (ay + by) * 0.5);
        let col = if siph { [1.0, 0.2, 0.2] } else if hot > 0.5 { [1.0, 0.45, 0.1] } else { [0.6, 0.68, 0.78] };
        q.line(ax, ay, bx, by, if c[6].as_u64().unwrap_or(1) == 0 { 3.0 } else { 1.5 }, dim(col, m.max(0.3)));
    }
    for b in s["blds"].as_array().unwrap_or(&vec![]) {
        let kind = b[1].as_u64().unwrap_or(0) as usize; let team = b[2].as_u64().unwrap_or(0);
        let sz = if kind < SIZE.len() { SIZE[kind] } else if kind == 19 || kind == 20 || kind == 17 { 2.0 } else { 1.0 };
        let (x, y) = (b[3].as_f64().unwrap_or(0.0) as f32 * T, b[4].as_f64().unwrap_or(0.0) as f32 * T); let w = sz * T; let m = lit(x + w * 0.5, y + w * 0.5);
        let col = if kind < BCOL.len() { BCOL[kind] } else { [0.6, 0.6, 0.6] };
        q.rect(x + 3.0, y + 5.0, w, w, [0.0, 0.0, 0.0, 0.4]);
        q.rect(x, y, w, w, dim([0.11, 0.10, 0.09], m));
        q.rect(x + 3.0, y + 3.0, w - 6.0, w - 6.0, dim([col[0] * 0.55, col[1] * 0.55, col[2] * 0.55], m));
        q.rect(x + w * 0.3, y + w * 0.3, w * 0.4, w * 0.4, dim(col, m));
        q.rect(x, y - 3.0, w, 3.0, dim(if team == 0 { [0.22, 0.74, 0.97] } else if team == 1 { [0.94, 0.27, 0.27] } else { [0.5, 0.8, 0.1] }, m.max(0.4)));
        let hp = b[6].as_f64().unwrap_or(1.0) as f32 / b[7].as_f64().unwrap_or(1.0) as f32;
        if hp < 1.0 { q.rect(x, y - 10.0, w, 4.0, [0.0, 0.0, 0.0, 0.7]); q.rect(x, y - 10.0, w * hp, 4.0, [0.3, 0.9, 0.4, 1.0]); }
        if b[0].as_u64().unwrap_or(0) == mode.sel_bld as u64 { q.frame(x - 4.0, y - 4.0, w + 8.0, w + 8.0, 2.0, [0.3, 0.9, 0.4, 1.0]); }
    }
    for u in s["units"].as_array().unwrap_or(&vec![]) {
        let kind = u[1].as_u64().unwrap_or(0); let team = u[2].as_u64().unwrap_or(0);
        let (x, y, a) = (u[3].as_f64().unwrap_or(0.0) as f32 * T, u[4].as_f64().unwrap_or(0.0) as f32 * T, u[5].as_f64().unwrap_or(0.0) as f32);
        let m = lit(x, y); let r = if kind == 2 || kind == 3 { 13.0 } else { 8.0 };
        let col = if team == 0 { [0.45, 0.75, 0.15] } else if team == 1 { [0.85, 0.2, 0.2] } else { [0.4, 0.6, 0.15] };
        let (c, s_) = (a.cos(), a.sin());
        q.quad([[x - c * r + s_ * r * 0.7, y - s_ * r - c * r * 0.7], [x + c * r + s_ * r * 0.7, y + s_ * r - c * r * 0.7], [x + c * r - s_ * r * 0.7, y + s_ * r + c * r * 0.7], [x - c * r - s_ * r * 0.7, y - s_ * r + c * r * 0.7]], dim(col, m.max(0.25)));
        q.line(x, y, x + c * (r + 8.0), y + s_ * (r + 8.0), 3.0, dim([0.05, 0.05, 0.05], m.max(0.25)));
        if u[0].as_u64().unwrap_or(0) == mode.sel_unit as u64 { q.frame(x - 18.0, y - 18.0, 36.0, 36.0, 2.0, [0.3, 0.9, 0.4, 1.0]); }
    }
    if let Some((x0, y0)) = mode.drag { q.frame(x0.min(mode.mouse.0), y0.min(mode.mouse.1), (mode.mouse.0 - x0).abs(), (mode.mouse.1 - y0).abs(), 2.0, [0.3, 0.9, 0.4, 1.0]); }
    let Some(mut mesh) = meshes.get_mut(&h.world) else { return };
    *mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, q.pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, q.col);
    mesh.insert_indices(Indices::U32(q.idx));
}

fn input_system(
    keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mut wheel: MessageReader<MouseWheel>, mut motion: MessageReader<MouseMotion>,
    windows: Query<&Window>, time: Res<Time>, mut sim: ResMut<SimRes>, mut view: ResMut<View2>, mut mode: ResMut<Mode>, mut cam: Query<&mut Transform, With<Camera>>,
) {
    let Ok(win) = windows.single() else { return };
    let (vw, vh) = (win.width(), win.height());
    let dt = time.delta_secs();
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
    if let Ok(mut t) = cam.single_mut() { t.translation = Vec3::new(view.x, -view.y, 0.0); t.scale = Vec3::splat(view.zoom); }
    let (mx, my) = mode.mouse; let (tx, ty) = ((mx / T).floor() as i32, (my / T).floor() as i32);

    if keys.just_pressed(KeyCode::Space) { mode.paused = !mode.paused; }
    if keys.just_pressed(KeyCode::KeyH) { let (cx, cy) = sim.0.core_pos(TEAM_PLAYER); view.x = cx * T - vw / view.zoom * 0.5; view.y = cy * T - vh / view.zoom * 0.5; }
    if keys.just_pressed(KeyCode::KeyB) { mode.kind = if mode.kind == 1 { 0 } else { 1 }; mode.build = -1; }
    if keys.just_pressed(KeyCode::KeyC) { mode.kind = if mode.kind == 2 { 0 } else { 2 }; mode.build = -1; }
    if keys.just_pressed(KeyCode::KeyV) { mode.kind = 3; mode.build = if sim.0.tech[1] >= 2 { 12 } else { 11 }; }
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
            let sz = if (mode.build as usize) < SIZE.len() { SIZE[mode.build as usize] as i32 } else { 1 };
            let r = sim.0.command(&json!({"t":"place","k":mode.build,"x":tx - (sz - 1) / 2,"y":ty - (sz - 1) / 2,"d":0}));
            if !r["ok"].as_bool().unwrap_or(false) { eprintln!("{}", r["e"]); }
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
    if mode.paused { t.push_str("\nПАУЗА [Space]"); }
    if mode.over { t.push_str(if s["over"].as_u64().unwrap_or(0) == 1 { "\nПОБЕДА! [R] — новая игра" } else { "\nПОРАЖЕНИЕ [R] — новая игра" }); }
    if let Ok(mut text) = texts.get_mut(h.hud) { **text = t; }
}
