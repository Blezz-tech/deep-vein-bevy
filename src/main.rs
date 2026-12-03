mod model;
#[cfg(test)]
mod model_tests;
mod textures;
mod visuals;
mod ui;
mod input;
mod css;
mod touch;

use bevy::prelude::*;
use bevy::window::PresentMode;
use bevy_egui::{egui, EguiPlugin};
use model::*;

pub const TILE: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiMode {
    Select,
    Mine,
    Link,
    LinkTarget,
    Build(BKind),
    Bulldoze,
}

#[derive(Resource)]
pub struct UiState {
    pub mode: UiMode,
    pub mouse_tile: (i32, i32),
    pub mouse_world: Vec2,
    pub dragging: bool,
    pub drag_start: Vec2,
    pub drag_current: Vec2,
    pub link_sources: Vec<u32>,
    pub show_tech: bool,
    pub show_help: bool,
    pub fonts_loaded: bool,
    pub toasts: Vec<Toast>,
    pub end_dismissed: bool,
    /// Screen-space rectangles of interactive HUD widgets (physical pixels).
    pub hover_rects: Vec<egui::Rect>,
    /// Camera zoom in CSS pixels (independent of the internal render scale).
    pub zoom: f32,
    /// Накопленное пальцами смещение камеры в пикселях (применяется в camera_control).
    pub pan_pending: Vec2,
    /// Стиль egui уже переключён на сенсорный (крупные элементы).
    pub touch_style: bool,
}
impl Default for UiState {
    fn default() -> Self {
        Self { mode: UiMode::Select, mouse_tile: (0,0), mouse_world: Vec2::ZERO, dragging: false,
            drag_start: Vec2::ZERO, drag_current: Vec2::ZERO, link_sources: Vec::new(),
            show_tech: false, show_help: false, fonts_loaded: false, toasts: Vec::new(), end_dismissed: false,
            hover_rects: Vec::new(), zoom: 0.82, pan_pending: Vec2::ZERO, touch_style: false }
    }
}
impl UiState {
    pub fn push_toast(&mut self, title: &str, text: &str) {
        self.toasts.push(Toast { title: title.into(), text: text.into(), kind: MsgKind::Warning, life: 3.5 });
    }
}

#[derive(Clone)]
pub struct Toast { pub title: String, pub text: String, pub kind: MsgKind, pub life: f32 }

fn main() {
    // Сенсорные браузерные жесты (зум щипком, прокрутка, меню по долгому
    // нажатию) перехватываем до создания окна.
    #[cfg(target_arch = "wasm32")]
    css::block_browser_gestures();

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Deep Vein Logistics — Глубинная жила".into(),
                // На вебе фиксируем scale factor = 1: тогда CSS-пиксель, пиксель
                // буфера и координата касания — это одно и то же число.
                resolution: (1280.0, 720.0).into(),
                present_mode: PresentMode::AutoVsync,
                desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
                // Планшет: без наследия попапа «включить полный экран».
                resizable: true,
                canvas: Some("#bevy".into()),
                fit_canvas_to_parent: false,
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        }).set(ImagePlugin::default_nearest()))
        .add_plugins(EguiPlugin)
        .insert_resource(ClearColor(Color::srgb(0.012, 0.018, 0.022)))
        .insert_resource(Msaa::Off)
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource(Game::new(0xD33F_12A7))
        .init_resource::<UiState>()
        .init_resource::<visuals::Visuals>()
        .init_resource::<css::RenderScale>()
        .init_resource::<css::LastFit>()
        .init_resource::<touch::TouchState>()
        .add_systems(Startup, setup_camera)
        .add_systems(Startup, visuals::setup_world.after(setup_camera))
        .add_systems(Update, input::shortcuts.before(touch::touch_control))
        .add_systems(Update, input::camera_control.after(input::mouse_input))
        .add_systems(FixedUpdate, simulation_step)
        .add_systems(Startup, css::startup_fit)
        .add_systems(Update, css::keep_fitted)
        .add_systems(Update, css::sync_ui_scale)
        .add_systems(Update, input::mouse_input.after(touch::touch_control).before(ui::ui_system))
        .add_systems(Update, touch::touch_control.before(ui::ui_system))
        .add_systems(Update, visuals::sync_terrain)
        .add_systems(Update, visuals::cull_terrain)
        .add_systems(Update, visuals::sync_structures)
        .add_systems(Update, visuals::sync_actors)
        .add_systems(Update, visuals::draw_gizmos)
        .add_systems(Update, ui::ui_system)
        .run();
}

fn setup_camera(mut commands: Commands, game: Res<Game>) {
    let core = game.buildings.iter().find(|b| b.kind == BKind::Core).unwrap();
    commands.spawn(Camera2dBundle {
        transform: Transform::from_translation((core.pos() * TILE).extend(1000.0)),
        projection: OrthographicProjection {
            scale: 0.82,
            ..default()
        },
        ..default()
    });
}

fn simulation_step(time: Res<Time<Fixed>>, mut game: ResMut<Game>) {
    if !game.started || game.paused { return; }
    let dt = (time.delta_seconds() * game.speed).min(0.12);
    game.update(dt);
}