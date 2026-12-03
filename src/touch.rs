//! Сенсорное управление (планшеты, телефоны, тач-экраны ноутбуков).
//!
//! Мышь в игре — это ЛКМ (выбор/рамка/постройка), ПКМ (приказ, отмена,
//! демонтаж) и колесо (зум). На тач-экране их нет, поэтому жесты переводятся
//! в те же самые действия:
//!
//! | Жест                         | Действие                          |
//! |------------------------------|-----------------------------------|
//! | Короткий тап                 | ЛКМ: выбор юнита/здания, постройка |
//! | Тап-перетаскивание (режимы)  | Рамка: бурение, конвейеры, выделение в режиме выбора — панорама |
//! | Долгое нажатие (≥ 0.45 с)    | ПКМ: приказ юнитам, демонтаж, отмена |
//! | Два пальца: тап              | ПКМ-отмена (выйти из режима)      |
//! | Два пальца: сдвиг            | Панорама камеры                   |
//! | Щипок                        | Зум                               |
//!
//! Ключевой принцип: в режиме выбора перетаскивание одним пальцем двигает
//! камеру (иначе на планшете некуда панорамировать), а рамка выделения
//! включается двумя пальцами. В режимах бурения/логистики/строительства
//! перетаскивание рисует рамку — это и есть основная работа в этих режимах.
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use std::collections::HashMap;

use crate::input::{apply_pointer, PointerFrame};
use crate::model::Game;
use crate::{UiMode, UiState};

/// Смещение (в пикселях буфера), после которого тап превращается в жест.
const TAP_SLOP: f32 = 16.0;
/// Максимальная длительность тапа.
const TAP_MAX: f32 = 0.32;
/// После этого времени неподвижное касание считается долгим нажатием (ПКМ).
const LONG_PRESS: f32 = 0.5;
/// Сколько секунд после касания игнорировать синтетические события мыши:
/// некоторые браузеры присылают и touch, и mouse на одно нажатие.
const MOUSE_SUPPRESS: f32 = 0.6;

struct Press {
    start: Vec2,
    world: Vec2,
    age: f32,
    moved: bool,
    long_sent: bool,
}

struct Pinch {
    dist0: f32,
    zoom0: f32,
}

#[derive(Resource)]
pub struct TouchState {
    /// Интерфейс в сенсорном режиме (крупные кнопки, подсказки жестами).
    pub enabled: bool,
    /// Хотя бы один палец на экране.
    pub touching: bool,
    /// Секунд с последнего касания — для подавления дублей мыши.
    pub since_touch: f32,
    fingers: HashMap<u64, Vec2>,
    press: Option<Press>,
    pinch: Option<Pinch>,
    mid_prev: Option<Vec2>,
    /// Был ли жест панорамой/щипком (тогда отпускание не считается тапом).
    gesture_moved: bool,
    /// Два пальца коснулись и поднялись без движения — это «правая кнопка».
    two_finger_armed: bool,
    two_finger_tap: bool,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            // `?touch=1` форсирует сенсорный HUD (полезно для отладки на ПК),
            // иначе режим включится сам при первом касании.
            enabled: crate::css::url_flag("touch"),
            touching: false,
            since_touch: 99.0,
            fingers: HashMap::new(),
            press: None,
            pinch: None,
            mid_prev: None,
            gesture_moved: false,
            two_finger_armed: false,
            two_finger_tap: false,
        }
    }
}

/// winit-координаты касаний -> пиксели буфера.
///
/// winit на вебе нормирует позиции на CSS-размер элемента и умножает на
/// max(DPR, разрешение буфера), поэтому:
///   позиция_winit = CSS * max(dpr, buffer_css_ratio)
/// Значит, чтобы получить CSS: делим на это число, а чтобы пиксели буфера —
/// умножаем на buffer_css_ratio.
fn buffer_per_touch_input(window: &Window) -> f32 {
    crate::css::buffer_per_css(window)
}

fn midpoint(fingers: &HashMap<u64, Vec2>) -> Vec2 {
    let mut it = fingers.values();
    let first = *it.next().unwrap_or(&Vec2::ZERO);
    if fingers.len() < 2 {
        return first;
    }
    let sum = fingers.values().fold(Vec2::ZERO, |a, b| a + *b);
    sum / fingers.len() as f32
}

/// Расстояние между первыми двумя пальцами (для щипка).
fn spread(fingers: &HashMap<u64, Vec2>) -> f32 {
    let mut it = fingers.values();
    let a = *it.next().unwrap_or(&Vec2::ZERO);
    let b = *it.next().unwrap_or(&a);
    a.distance(b).max(1.0)
}

/// Превращает касания в те же действия, что даёт мышь.
#[allow(clippy::too_many_arguments)]
pub fn touch_control(
    mut events: EventReader<TouchInput>,
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    mut state: ResMut<TouchState>,
) {
    let dt = time.delta_seconds();
    state.since_touch = (state.since_touch + dt).min(99.0);

    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, camera_transform)) = cameras.get_single() else { return };
    let Some(ctx) = contexts.try_ctx_mut() else { return };

    // В режиме выбора один палец панорамирует камеру; в остальных режимах —
    // рисует рамку (бурение, конвейеры, выделение рамкой двумя пальцами).
    let drag_pans = ui.mode == UiMode::Select;

    let mut frames: Vec<PointerFrame> = Vec::new();
    let mut pan = Vec2::ZERO;

    // Систем координат три, и путать их нельзя:
    //   * winit отдаёт касания в пикселях буфера (после понижения разрешения
    //     это CSS × render_scale, но не меньше CSS/DPR);
    //   * камера и 3D-сцена живут в пикселях буфера;
    //   * интерфейс egui — в CSS-пикселях.
    // Здесь считаем оба множителя один раз на кадр.
    let buffer_per_touch = buffer_per_touch_input(&window);
    // Точки egui: пиксели буфера делим на его масштаб (ppp). Считаем на кадр.
    let ppp = ctx.pixels_per_point().max(0.05);

    for ev in events.read() {
        state.since_touch = 0.0;
        state.enabled = true;
        let pos = ev.position * buffer_per_touch;
        match ev.phase {
            TouchPhase::Started => {
                state.fingers.insert(ev.id, pos);
                state.touching = true;
                if state.fingers.len() == 1 {
                    let world = camera.viewport_to_world_2d(camera_transform, pos).unwrap_or(Vec2::ZERO);
                    state.press = Some(Press { start: pos, world, age: 0.0, moved: false, long_sent: false });
                    state.gesture_moved = false;
                    state.two_finger_armed = false;
                    state.mid_prev = Some(pos);
                    // Призрачный курсор сразу под пальцем: видно, куда встанет здание.
                    ui.mouse_tile = ((world / crate::TILE).x.round() as i32, (world / crate::TILE).y.round() as i32);
                    ui.mouse_world = world / crate::TILE;
                } else if state.fingers.len() == 2 {
                    // Второй палец: отменяем одиночный жест и заводим щипок.
                    state.press = None;
                    state.two_finger_armed = true;
                    state.pinch = Some(Pinch { dist0: spread(&state.fingers), zoom0: ui.zoom });
                    state.mid_prev = Some(midpoint(&state.fingers));
                }
            }
            TouchPhase::Moved => {
                let Some(prev) = state.fingers.insert(ev.id, pos) else { continue };
                let delta = pos - prev;
                if state.fingers.len() >= 2 {
                    let mid = midpoint(&state.fingers);
                    if let Some(prev_mid) = state.mid_prev {
                        pan += mid - prev_mid;
                    }
                    state.mid_prev = Some(mid);
                    state.gesture_moved = true;
                    state.two_finger_armed = false;
                } else {
                    if let Some(press) = &mut state.press {
                        press.age += dt;
                        if press.start.distance(pos) > TAP_SLOP {
                            press.moved = true;
                        }
                        if drag_pans {
                            // Панорама: копим смещение, камера применит его сама.
                            if press.moved { pan += delta; state.gesture_moved = true; }
                        } else {
                            // Рамка: обновляем конец рамки, как это делает мышь.
                            let world = camera.viewport_to_world_2d(camera_transform, pos).unwrap_or(press.world);
                            ui.mouse_world = world / crate::TILE;
                            ui.mouse_tile = ((world / crate::TILE).x.round() as i32, (world / crate::TILE).y.round() as i32);
                            frames.push(PointerFrame {
                                world,
                                left_down: true,
                                left_just_pressed: !press.moved && press.start.distance(pos) <= TAP_SLOP,
                                left_just_released: false,
                                right_just_pressed: false,
                                shift: false,
                                ctrl: false,
                            });
                        }
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                state.fingers.remove(&ev.id);
                state.touching = !state.fingers.is_empty();

                if let Some(press) = state.press.take() {
                    let tap = !press.moved
                        && ev.phase == TouchPhase::Ended
                        && press.age <= TAP_MAX
                        && state.fingers.is_empty();
                    if tap {
                        // Одиночный тап = ЛКМ (нажатие и отпускание в одном кадре).
                        frames.push(PointerFrame {
                            world: press.world,
                            left_down: false,
                            left_just_pressed: true,
                            left_just_released: true,
                            right_just_pressed: false,
                            shift: false,
                            ctrl: false,
                        });
                    } else if !drag_pans && press.moved {
                        // Конец рамки.
                        frames.push(PointerFrame {
                            world: press.world,
                            left_down: false,
                            left_just_pressed: false,
                            left_just_released: true,
                            right_just_pressed: false,
                            shift: false,
                            ctrl: false,
                        });
                    }
                }

                if state.fingers.is_empty() {
                    // Оба пальца ушли быстро и без движения → «правая кнопка».
                    if state.two_finger_armed && !state.gesture_moved {
                        state.two_finger_tap = true;
                    }
                    state.two_finger_armed = false;
                    state.pinch = None;
                    state.mid_prev = None;
                } else if state.fingers.len() == 1 {
                    // Один палец остался после щипка — продолжаем панораму им.
                    let pos = *state.fingers.values().next().unwrap();
                    state.mid_prev = Some(pos);
                    state.pinch = None;
                    state.press = Some(Press { start: pos, world: Vec2::ZERO, age: 1.0, moved: true, long_sent: true });
                }
            }
        }
    }

    // Долгое нажатие превращается в ПКМ, не дожидаясь отпускания пальца:
    // так приказ отряду отдаётся без «прилипшего» выделения.
    if let Some(press) = &mut state.press {
        press.age += dt;
        if !press.long_sent && !press.moved && press.age >= LONG_PRESS {
            press.long_sent = true;
            frames.push(PointerFrame {
                world: press.world,
                left_down: false,
                left_just_pressed: false,
                left_just_released: false,
                right_just_pressed: true,
                shift: false,
                ctrl: false,
            });
        }
    }

    if state.two_finger_tap {
        state.two_finger_tap = false;
        let world = camera.viewport_to_world_2d(camera_transform, midpoint(&state.fingers)).unwrap_or(Vec2::ZERO);
        frames.push(PointerFrame {
            world,
            left_down: false,
            left_just_pressed: false,
            left_just_released: false,
            right_just_pressed: true,
            shift: false,
            ctrl: false,
        });
    }

    // Щипок: масштаб меняется относительно стартового, а не накопительно.
    if let Some(pinch) = &state.pinch {
        let now = spread(&state.fingers);
        let ratio = (pinch.dist0 / now).clamp(0.25, 4.0);
        let target = (pinch.zoom0 * ratio).clamp(0.36, 2.6);
        if (ui.zoom - target).abs() > 0.0005 {
            ui.zoom = target;
        }
    }

    if game.started {
        // Переводим накопленную панораму в пиксели → камера применит с учётом зума.
        ui.pan_pending += pan;
        for frame in frames {
            let screen = frame.world_to_screen(camera, camera_transform);
            let over_ui = crate::ui::pointer_on_ui_points(ctx, screen / ppp);
            apply_pointer(&mut game, &mut ui, &frame, over_ui);
        }
    } else {
        // На титульном экране любой тап начинает экспедицию.
        if !state.fingers.is_empty() || state.since_touch < 0.05 {
            game.started = true;
        }
    }
}
