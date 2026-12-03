use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use crate::model::*;
use crate::{UiMode, UiState, Game, TILE};

/// Один «кадр указателя»: позиция в мире плюс кнопки. Мышь заполняет его из
/// `ButtonInput`, касания — из жестов. Дальше оба пути идут одной функцией
/// `apply_pointer`, поэтому тач и мышь не могут разойтись в поведении.
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerFrame {
    pub world: Vec2,
    pub left_down: bool,
    pub left_just_pressed: bool,
    pub left_just_released: bool,
    pub right_just_pressed: bool,
    pub shift: bool,
    pub ctrl: bool,
}

impl PointerFrame {
    /// Обратное преобразование: мир -> пиксели окна (нужно, чтобы понять,
    /// попал ли палец в панель интерфейса).
    pub fn world_to_screen(&self, camera: &Camera, camera_transform: &GlobalTransform) -> Vec2 {
        camera
            .world_to_viewport(camera_transform, self.world.extend(0.0))
            .unwrap_or(Vec2::new(-10000.0, -10000.0))
    }
}

pub fn camera_control(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<bevy::input::mouse::MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<Game>,
    render_scale: Res<crate::css::RenderScale>,
    touch: Res<crate::touch::TouchState>,
    mut ui_state: ResMut<UiState>,
    mut query: Query<(&mut Transform, &mut OrthographicProjection), With<Camera2d>>,
) {
    let Ok((mut transform, mut projection)) = query.get_single_mut() else { return };
    if !game.started { return; }
    let dt = time.delta_seconds();
    let mut pan = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { pan.y += 1.0; }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { pan.y -= 1.0; }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) { pan.x -= 1.0; }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { pan.x += 1.0; }
    if let Ok(window) = windows.get_single() {
        // В сенсорном режиме курсор «прилипает» к краю и камера уезжала бы сама.
        if let (Some(cursor), false) = (window.cursor_position(), touch.enabled && touch.since_touch < 2.0) {
            let margin = 8.0;
            if cursor.x < margin { pan.x -= 1.0; }
            if cursor.x > window.width() - margin { pan.x += 1.0; }
            if cursor.y < margin { pan.y += 1.0; }
            if cursor.y > window.height() - margin { pan.y -= 1.0; }
        }
    }
    let zoom = ui_state.zoom;
    transform.translation += (pan.normalize_or_zero() * 520.0 * zoom * dt).extend(0.0);
    // Смещение от пальцев: переводим пиксели в мировые единицы с учётом зума.
    let pan_px = std::mem::take(&mut ui_state.pan_pending);
    if pan_px != Vec2::ZERO {
        transform.translation.x -= pan_px.x * zoom;
        transform.translation.y += pan_px.y * zoom;
    }
    for event in wheel.read() {
        ui_state.zoom = (ui_state.zoom * (1.0 - event.y * 0.11)).clamp(0.36, 2.6);
    }
    // Zoom is expressed in CSS pixels so the visible slice of the mine does not
    // change when the adaptive renderer lowers the internal resolution.
    projection.scale = (ui_state.zoom / render_scale.scale.max(0.05)).clamp(0.2, 6.0);
    if keys.just_pressed(KeyCode::Space) { /* handled in shortcuts */ }
    if keys.just_pressed(KeyCode::Home) {
        if let Some(core) = game.buildings.iter().find(|b| b.kind == BKind::Core) {
            transform.translation = (core.pos() * TILE).extend(1000.0);
        }
    }
    transform.translation.x = transform.translation.x.clamp(-TILE, MW as f32 * TILE);
    transform.translation.y = transform.translation.y.clamp(-TILE, MH as f32 * TILE);
    transform.translation.z = 1000.0;
}

pub fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
) {
    if !game.started { return; }
    if keys.just_pressed(KeyCode::Space) && !ui.show_help { game.paused = !game.paused; }
    if keys.just_pressed(KeyCode::F1) { ui.show_help = !ui.show_help; }
    if keys.just_pressed(KeyCode::KeyT) { ui.show_tech = !ui.show_tech; }
    if keys.just_pressed(KeyCode::KeyB) { ui.mode = UiMode::Mine; ui.link_sources.clear(); }
    if keys.just_pressed(KeyCode::KeyC) { ui.mode = UiMode::Link; ui.link_sources.clear(); }
    if keys.just_pressed(KeyCode::KeyV) { ui.mode = UiMode::Build(BKind::Pole); ui.link_sources.clear(); }
    if keys.just_pressed(KeyCode::KeyX) { ui.mode = UiMode::Bulldoze; }
    if keys.just_pressed(KeyCode::KeyG) { let _ = game.produce_unit(false); }
    if keys.just_pressed(KeyCode::KeyF) {
        for u in game.units.iter_mut().filter(|u| u.selected) { u.lights_off = !u.lights_off; }
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        if let Some(kind) = game.selected_building.and_then(|id| game.building(id)).map(|b| b.kind) {
            ui.mode = UiMode::Build(kind); ui.push_toast("ПИПЕТКА", &format!("Выбрано: {}", kind.def().name));
        }
    }
    let hotkeys = [
        (KeyCode::Digit1, 0), (KeyCode::Digit2, 1), (KeyCode::Digit3, 2), (KeyCode::Digit4, 3),
        (KeyCode::Digit5, 4), (KeyCode::Digit6, 5), (KeyCode::Digit7, 6), (KeyCode::Digit8, 7),
        (KeyCode::Digit9, 8), (KeyCode::Digit0, 9),
    ];
    for (key, index) in hotkeys {
        if keys.just_pressed(key) && index < BUILD_ORDER.len() {
            let kind = BUILD_ORDER[index];
            if game.unlocked(kind) { ui.mode = UiMode::Build(kind); ui.link_sources.clear(); }
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        ui.dragging = false; ui.mode = UiMode::Select; ui.link_sources.clear(); ui.show_help = false; ui.show_tech = false;
    }
}

fn cursor_world(window: &Window, camera: &Camera, camera_transform: &GlobalTransform) -> Option<Vec2> {
    match window.cursor_position() {
        Some(cursor) => camera.viewport_to_world_2d(camera_transform, cursor),
        None => {
            #[cfg(target_arch = "wasm32")]
            {
                // The browser window may never have received a winit cursor event; fall
                // back to the last known CSS viewport size.
                let css = crate::css::viewport()?;
                camera.viewport_to_world_2d(camera_transform, Vec2::new(css.x * 0.5, css.y * 0.5))
            }
            #[cfg(not(target_arch = "wasm32"))]
            { None }
        }
    }
}

pub fn mouse_input(
    mut contexts: EguiContexts,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    touch: Res<crate::touch::TouchState>,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
) {
    if !game.started { return; }
    // Браузер после касания дублирует его событиями мыши — иначе постройка
    // срабатывала бы дважды.
    if touch.enabled && touch.since_touch < 0.6 { return; }
    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, camera_transform)) = cameras.get_single() else { return };
    let Some(world) = cursor_world(window, camera, camera_transform) else { return };

    let ctx = contexts.ctx_mut();
    let over_ui = crate::ui::pointer_on_ui(ctx, &window);
    let frame = PointerFrame {
        world,
        left_down: buttons.pressed(MouseButton::Left),
        left_just_pressed: buttons.just_pressed(MouseButton::Left),
        left_just_released: buttons.just_released(MouseButton::Left),
        right_just_pressed: buttons.just_pressed(MouseButton::Right),
        shift: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        ctrl: keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight),
    };
    apply_pointer(&mut game, &mut ui, &frame, over_ui);
}

/// Единая обработка указателя: и мышь, и тач приводят сюда.
pub fn apply_pointer(game: &mut Game, ui: &mut UiState, frame: &PointerFrame, over_ui: bool) {
    let tile_pos = frame.world / TILE;
    let tile = (tile_pos.x.round() as i32, tile_pos.y.round() as i32);
    ui.mouse_tile = tile;
    ui.mouse_world = tile_pos;

    if over_ui || ui.show_help || ui.show_tech {
        if frame.left_just_released || frame.right_just_pressed { ui.dragging = false; }
        return;
    }
    if frame.right_just_pressed {
        ui.dragging = false;
        if ui.mode != UiMode::Select || !ui.link_sources.is_empty() {
            ui.mode = UiMode::Select; ui.link_sources.clear(); return;
        }
        let has_selection = game.units.iter().any(|u| u.selected);
        if has_selection {
            let target_enemy = game.enemies.iter().find(|e| e.pos.distance(tile_pos) < 1.2).map(|e| e.id);
            game.command_units(tile_pos, target_enemy);
            game.particles.push(Particle { pos: tile_pos, vel: Vec2::ZERO, life: 0.5, max: 0.5, color: [0.35,0.85,0.88], size: 8.0 });
        } else if let Some(id) = game.building_at(tile.0, tile.1).map(|b| b.id) {
            game.remove_building(id);
        }
        return;
    }
    let shift = frame.shift;
    let ctrl = frame.ctrl;
    if frame.left_just_pressed {
        match ui.mode {
            UiMode::Build(kind) => {
                if let Err(e) = game.add_building(kind, tile.0, tile.1, false) {
                    ui.push_toast("РАЗМЕЩЕНИЕ", &e);
                } else if !shift { ui.mode = UiMode::Select; }
            }
            UiMode::Mine | UiMode::Link | UiMode::Select => {
                ui.dragging = true;
                ui.drag_start = tile_pos;
                ui.drag_current = tile_pos;
            }
            UiMode::LinkTarget => {
                if let Some(target) = game.building_at(tile.0, tile.1).map(|b| b.id) {
                    if matches!(game.building(target).map(|b| b.kind), Some(BKind::Core | BKind::Storage | BKind::Smelter | BKind::Generator | BKind::Electronics | BKind::Ammo | BKind::Research | BKind::Turret)) {
                        match game.create_links(&ui.link_sources, target) {
                            Ok(_) => { ui.link_sources.clear(); ui.mode = UiMode::Select; }
                            Err(error) => ui.push_toast("ЛОГИСТИКА", &error),
                        }
                    } else { ui.push_toast("ЛОГИСТИКА", "Приёмник не принимает ресурсы"); }
                } else { ui.push_toast("ЛОГИСТИКА", "Кликните по зданию-приёмнику"); }
            }
            UiMode::Bulldoze => {
                if let Some(id) = game.building_at(tile.0, tile.1).map(|b| b.id) { game.remove_building(id); }
            }
        }
    }
    if ui.dragging && frame.left_down { ui.drag_current = tile_pos; }
    if ui.dragging && frame.left_just_released {
        ui.dragging = false;
        let a = ui.drag_start; let b = tile_pos;
        let (minx, maxx) = (a.x.min(b.x).round() as i32, a.x.max(b.x).round() as i32);
        let (miny, maxy) = (a.y.min(b.y).round() as i32, a.y.max(b.y).round() as i32);
        match ui.mode {
            UiMode::Mine => {
                match game.designate_mine(minx, miny, maxx, maxy) {
                    Ok(_) => {}
                    Err(e) => ui.push_toast("БУРЕНИЕ", &e),
                }
            }
            UiMode::Link => {
                let mut sources = Vec::new();
                for building in &game.buildings {
                    if building.x >= minx && building.x <= maxx && building.y >= miny && building.y <= maxy && !building.kind.def().outputs.is_empty() {
                        sources.push(building.id);
                    }
                }
                sources.sort_unstable(); sources.dedup();
                if sources.is_empty() { ui.push_toast("ЛОГИСТИКА", "В рамке нет добывающих/производственных модулей"); }
                else { ui.link_sources = sources; ui.mode = UiMode::LinkTarget; ui.push_toast("ЛОГИСТИКА", "Теперь укажите здание-приёмник"); }
            }
            UiMode::Select => {
                let is_click = a.distance(b) < 0.6;
                if !ctrl { for u in &mut game.units { u.selected = false; } game.selected_building = None; }
                if is_click {
                    if let Some(unit) = game.units.iter().find(|u| u.pos.distance(tile_pos) < 0.9) { let id = unit.id; for u in &mut game.units { if u.id == id { u.selected = true; } } }
                    else if let Some(b) = game.building_at(tile.0, tile.1) { game.selected_building = Some(b.id); }
                } else {
                    for u in &mut game.units {
                        if u.pos.x >= minx as f32 - 0.5 && u.pos.x <= maxx as f32 + 0.5 && u.pos.y >= miny as f32 - 0.5 && u.pos.y <= maxy as f32 + 0.5 { u.selected = true; }
                    }
                    if game.units.iter().all(|u| !u.selected) {
                        if let Some(b) = game.buildings.iter().find(|b| b.x >= minx && b.x <= maxx && b.y >= miny && b.y <= maxy) { game.selected_building = Some(b.id); }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_click_on_hud_does_not_demolish_world() {
        let mut game = Game::new(12345);
        let id = game.add_building(BKind::Lamp, 13, 36, true).unwrap();
        let mut ui = UiState::default();
        let frame = PointerFrame {
            world: Vec2::new(13.0, 36.0) * TILE,
            right_just_pressed: true,
            ..default()
        };
        apply_pointer(&mut game, &mut ui, &frame, true);
        assert!(game.building(id).is_some());
    }
}
