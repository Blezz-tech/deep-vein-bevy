//! Browser glue.
//!
//! Two jobs:
//! 1. Keep the drawing buffer at a resolution the machine can actually push and
//!    stretch the canvas back to the full viewport with a CSS transform. winit
//!    reports the cursor in the element's local (untransformed) space, so picking
//!    stays exact.
//! 2. Watch the frame rate on the web and quietly step the internal resolution
//!    down when the GPU (or a software rasteriser) starts to struggle, then back
//!    up when there is headroom again.
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub const MIN_SCALE: f32 = 0.4;
pub const MAX_SCALE: f32 = 1.0;

#[derive(Resource, Default)]
pub struct LastFit {
    css: Vec2,
    scale: f32,
}

#[derive(Resource)]
pub struct RenderScale {
    pub scale: f32,
    acc: f32,
    frames: u32,
    cooldown: f32,
}

impl Default for RenderScale {
    fn default() -> Self {
        Self { scale: initial_scale(), acc: 0.0, frames: 0, cooldown: 1.0 }
    }
}

/// Optional `?render=0.7` URL parameter overrides the automatic scaling.
#[cfg(target_arch = "wasm32")]
fn initial_scale() -> f32 {
    let Some(win) = web_sys::window() else { return MAX_SCALE };
    let Ok(search) = win.location().search() else { return MAX_SCALE };
    let search = search.trim_start_matches('?').to_string();
    for pair in search.split('&') {
        if let Some(v) = pair.strip_prefix("render=") {
            if let Ok(v) = v.parse::<f32>() {
                return v.clamp(MIN_SCALE, MAX_SCALE);
            }
        }
    }
    // Start conservatively on big windows so the first seconds are already
    // smooth, then let the adaptive loop climb back towards full resolution.
    match viewport() {
        Some(css) if css.x * css.y > 1_100_000.0 => 0.6,
        Some(css) if css.x * css.y > 480_000.0 => 0.8,
        _ => MAX_SCALE,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn initial_scale() -> f32 { MAX_SCALE }

/// devicePixelRatio браузера: winit сообщает касания в физических пикселях
/// устройства, а буфер у нас равен CSS-пикселям.
pub fn dpr() -> f32 {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().map(|w| w.device_pixel_ratio() as f32).filter(|v| *v > 0.0).unwrap_or(1.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    { 1.0 }
}

/// Отладочная строка: реальный размер буфера канваса и CSS-размер окна.
pub fn canvas_size_text() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(win) = web_sys::window() else { return "n/a".into() };
        let Some(doc) = win.document() else { return "n/a".into() };
        let css = viewport().unwrap_or(Vec2::ZERO);
        use wasm_bindgen::JsCast;
        let (w, h, cw, ch) = match doc.get_element_by_id("bevy").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) {
            Some(c) => (c.width(), c.height(), c.client_width(), c.client_height()),
            None => (0, 0, 0, 0),
        };
        format!("{w}x{h} buf / {cw}x{ch} css-el / {:.0}x{:.0} css-win / dpr {:.2}", css.x, css.y, win.device_pixel_ratio())
    }
    #[cfg(not(target_arch = "wasm32"))]
    { "native".into() }
}

/// Разбор булевого флага из query-строки: `?touch=1` / `?touch=0`.
#[cfg(target_arch = "wasm32")]
pub fn url_flag(name: &str) -> bool {
    let Some(win) = web_sys::window() else { return false };
    let Ok(search) = win.location().search() else { return false };
    let search = search.trim_start_matches('?').to_lowercase();
    let mut value: Option<String> = None;
    for pair in search.split('&') {
        if let Some(v) = pair.strip_prefix(&format!("{}=", name)) {
            value = Some(v.to_string());
        } else if pair == name {
            value = Some("1".into());
        }
    }
    match value.as_deref() {
        Some("1") | Some("yes") | Some("true") | Some("on") => true,
        _ => false,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn url_flag(_name: &str) -> bool { false }

/// Браузерные жесты (прокрутка страницы, зум щипком, контекстное меню по
/// долгому нажатию, подсветка касанием) на планшете мешают игре.
/// Вызывается один раз при старте, только в браузере.
pub fn block_browser_gestures() {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::closure::Closure;

        let Some(win) = web_sys::window() else { return };
        let Some(doc) = win.document() else { return };

        // Единственный обработчик на touch-события с passive: false.
        let touch = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            if let Some(te) = ev.dyn_ref::<web_sys::TouchEvent>() {
                // Два пальца и больше — всегда жест игры, не браузера.
                if te.touches().length() > 1 { ev.prevent_default(); }
            }
        });
        for event in ["touchmove", "touchstart"] {
            let _ = doc
                .add_event_listener_with_callback_and_bool(event, touch.as_ref().unchecked_ref(), false);
        }
        let _ = win.add_event_listener_with_callback_and_bool(
            "gesturestart",
            touch.as_ref().unchecked_ref(),
            false,
        );
        touch.forget();

        // Контекстное меню по долгому нажатию перехватываем: ПКМ = долгий тап.
        let menu = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            ev.prevent_default();
        });
        let _ = doc.add_event_listener_with_callback("contextmenu", menu.as_ref().unchecked_ref());
        menu.forget();

        // Двойной тап не должен масштабировать страницу.
        let dbl = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            ev.prevent_default();
        });
        let _ = doc.add_event_listener_with_callback("dblclick", dbl.as_ref().unchecked_ref());
        dbl.forget();
    }
}

/// CSS viewport size in pixels.
#[cfg(target_arch = "wasm32")]
pub fn viewport() -> Option<Vec2> {
    let win = web_sys::window()?;
    let w = win.inner_width().ok()?.as_f64()? as f32;
    let h = win.inner_height().ok()?.as_f64()? as f32;
    Some(Vec2::new(w.max(320.0), h.max(180.0)))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn viewport() -> Option<Vec2> { None }

/// Applies the current render scale to the window and the page canvas.
pub fn apply_scale(window: &mut Window, scale: f32) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(css) = viewport() else { return };
        let rw = (css.x * scale).round().max(320.0);
        let rh = (css.y * scale).round().max(180.0);
        if (window.resolution.width() - rw).abs() > 0.5 || (window.resolution.height() - rh).abs() > 0.5 {
            window.resolution.set(rw, rh);
        }
        let Some(win) = web_sys::window() else { return };
        let Some(doc) = win.document() else { return };
        let Some(el) = doc.get_element_by_id("bevy") else { return };
        let Some(el) = el.dyn_ref::<web_sys::HtmlElement>() else { return };
        let style = el.style();
        let _ = style.set_property("position", "fixed");
        let _ = style.set_property("top", "0px");
        let _ = style.set_property("left", "0px");
        let _ = style.set_property("width", &format!("{rw}px"));
        let _ = style.set_property("height", &format!("{rh}px"));
        let _ = style.set_property("transform-origin", "0 0");
        let _ = style.set_property("transform", &format!("scale({:.5}, {:.5})", css.x / rw, css.y / rh));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (window, scale);
    }
}

/// Во сколько пикселей буфера превращается один CSS-пиксель.
pub fn buffer_per_css(window: &Window) -> f32 {
    let css = viewport().map(|v| v.x).unwrap_or(0.0);
    if css > 1.0 {
        (window.resolution.width() / css).max(0.05)
    } else {
        window.scale_factor().max(0.05)
    }
}

fn viewport_changed(window: &Window) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = window;
        return true; // дешёвая перезапись стиля; если ничего не изменилось — no-op
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = window;
        false
    }
}

pub fn startup_fit(mut q: Query<&mut Window, With<PrimaryWindow>>, scale: Res<RenderScale>) {
    if let Ok(mut w) = q.get_single_mut() {
        apply_scale(&mut w, scale.scale);
    }
}

// NOTE: egui's own scale factor is deliberately left alone. The HUD is laid out
// in buffer pixels and the canvas is stretched by CSS, so the interface keeps a
// constant on-screen size at every internal render scale.

/// The HUD is authored in CSS pixels, so tie egui's pixel ratio to the internal
/// render scale: the interface keeps exactly the same size on screen whatever
/// resolution the frame is rendered at.
pub fn sync_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    touch: Res<crate::touch::TouchState>,
    mut egui: ResMut<bevy_egui::EguiSettings>,
) {
    const UI_SCALE_BOOST: f32 = 1.45;
    let Ok(window) = windows.get_single() else { return };
    // Как и раньше: HUD свёрстан в буферных пикселях, а канвас растянут CSS —
    // пропорции проверены на настольном браузере. На планшете добавляем
    // немного, чтобы элементы были крупнее под палец.
    let physical = window.resolution.width().max(320.0);
    let boost = if touch.enabled { UI_SCALE_BOOST * 1.1 } else { UI_SCALE_BOOST };
    let want = (physical / 1600.0 * boost).clamp(0.62, boost);
    if (egui.scale_factor - want).abs() > 0.001 {
        egui.scale_factor = want;
    }
}

pub fn keep_fitted(
    mut q: Query<&mut Window, With<PrimaryWindow>>,
    mut scale: ResMut<RenderScale>,
    mut last: ResMut<LastFit>,
    touch: Res<crate::touch::TouchState>,
    time: Res<Time>,
) {
    let Ok(mut w) = q.get_single_mut() else { return };
    let dt = time.delta_seconds();
    scale.acc += dt;
    scale.frames += 1;
    scale.cooldown = (scale.cooldown - dt).max(0.0);
    let mut changed = false;
    if scale.acc >= 2.0 && scale.frames > 20 {
        let fps = scale.frames as f32 / scale.acc;
        if scale.cooldown <= 0.0 {
            if fps < 46.0 && scale.scale > MIN_SCALE {
                scale.scale = (scale.scale - 0.15).max(MIN_SCALE);
                scale.cooldown = 2.0;
                changed = true;
                info!("render scale -> {:.2} ({} fps)", scale.scale, fps as i32);
            } else if fps > 58.0 && scale.scale < MAX_SCALE {
                scale.scale = (scale.scale + 0.05).min(MAX_SCALE);
                scale.cooldown = 4.0;
                changed = true;
                info!("render scale -> {:.2} ({} fps)", scale.scale, fps as i32);
            }
        }
        scale.acc = 0.0;
        scale.frames = 0;
    }
    let _ = (&mut last, &touch);
    if changed || viewport_changed(&w) {
        apply_scale(&mut w, scale.scale);
    }
}

