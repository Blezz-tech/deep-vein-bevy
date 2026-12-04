//! Рендер мира: карта текстурой «тайл на пиксель», мир одним мешем (квады),
//! гост постройки, рамки режимов, эффекты событий, миникарта.
//! Порт `web/src/dvl/render.ts` + `view()` из `web/src/dvl/game.ts`.
//!
//! Сознательные упрощения против веба: текстовых меток в мире нет (⚡/✖/«очередь»
//! заменены цветными маркерами — Bevy-текст в мире требует сущностей на каждый
//! значок), конструкционной анимации масштаба нет (0.27 с, не видно на снапшотах
//! 10 Гц), аддитивного смешивания свечения нет (общий меш, один материал).
use crate::{Handles, Mode, Snap, View2, T};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use deep_vein_sim::defs::*;
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::PI;

// ── палитра (hex из render.ts → float) ───────────────────────────────────────
pub(crate) const BCOL: [[f32; 3]; 23] = [
    [0.220, 0.741, 0.973], [0.961, 0.620, 0.043], [0.984, 0.573, 0.235], [0.133, 0.827, 0.933],
    [0.796, 0.835, 0.882], [0.973, 0.443, 0.443], [0.290, 0.871, 0.502], [0.753, 0.518, 0.988],
    [0.918, 0.702, 0.031], [0.976, 0.451, 0.086], [0.655, 0.545, 0.980], [0.580, 0.639, 0.722],
    [0.490, 0.827, 0.988], [0.204, 0.827, 0.600], [0.992, 0.902, 0.541], [0.996, 0.941, 0.541],
    [0.376, 0.647, 0.980], [0.984, 0.443, 0.522], [0.471, 0.443, 0.424], [0.659, 0.635, 0.620],
    [0.176, 0.831, 0.749], [0.937, 0.267, 0.267], [0.518, 0.800, 0.086],
];
const ITEM_COL: [[f32; 3]; 13] = [
    [0.71, 0.33, 0.04], [0.12, 0.14, 0.18], [0.92, 0.35, 0.05], [0.40, 0.91, 0.97], [0.89, 0.91, 0.94], [0.95, 0.96, 0.97],
    [0.98, 0.57, 0.24], [0.58, 0.64, 0.72], [0.20, 0.83, 0.60], [0.94, 0.27, 0.27], [0.98, 0.80, 0.08], [0.64, 0.90, 0.21], [0.96, 0.45, 0.71],
];
const BLACK: [f32; 3] = [0.0, 0.0, 0.0];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const BASE: [f32; 3] = [0.110, 0.098, 0.090]; // #1c1917 корпус зданий, траки
const NAVY: [f32; 3] = [0.059, 0.090, 0.165]; // #0f172a
const GRAY: [f32; 3] = [0.341, 0.325, 0.306]; // #57534e обесточенный глиф
const DARK: [f32; 3] = [0.161, 0.145, 0.141]; // #292524
const DARKER: [f32; 3] = [0.047, 0.039, 0.035]; // #0c0a09 подложки баров
const BODYLINE: [f32; 3] = [0.267, 0.251, 0.235]; // #44403c тело конвейера
const BULK: [f32; 3] = [0.659, 0.635, 0.620]; // #a8a29e
const GREEN: [f32; 3] = [0.290, 0.871, 0.502]; // #4ade80 выбор/ок
const RED: [f32; 3] = [0.937, 0.267, 0.267]; // #ef4444
const DARKRED: [f32; 3] = [0.498, 0.114, 0.114]; // #7f1d1d
const YELLOW: [f32; 3] = [0.984, 0.749, 0.141]; // #fbbf24
const ORANGE: [f32; 3] = [0.984, 0.573, 0.235]; // #fb923c
const PALE: [f32; 3] = [0.996, 0.941, 0.541]; // #fef08a
const LIGHTY: [f32; 3] = [0.992, 0.902, 0.541]; // #fde68a
const GOLD: [f32; 3] = [0.992, 0.878, 0.278]; // #fde047 прогресс
const SKY: [f32; 3] = [0.220, 0.741, 0.973]; // #38bdf8 логистика
const CABLE: [f32; 3] = [0.580, 0.639, 0.722]; // #94a3b8 провода
const SABOT: [f32; 3] = [0.988, 0.647, 0.647]; // #fca5a5 урон/саботаж
const LINERED: [f32; 3] = [0.863, 0.149, 0.149]; // #dc2626 вражеский пунктир
const ENEMYLINE: [f32; 3] = [0.357, 0.137, 0.125]; // #5b2320 вражеский конвейер
const OLIVE: [f32; 3] = [0.302, 0.486, 0.059]; // #4d7c0f свой корпус
const OLIVE_D: [f32; 3] = [0.247, 0.384, 0.071]; // #3f6212 нейтральный корпус
const UNIT_N: [f32; 3] = [0.745, 0.949, 0.596]; // #bef264 нейтральный светлый
const MAROON: [f32; 3] = [0.600, 0.106, 0.106]; // #991b1b вражеский корпус
const PINK: [f32; 3] = [0.949, 0.443, 0.443]; // #f87171
const LGREEN: [f32; 3] = [0.639, 0.898, 0.208]; // #a3e635
const ICE: [f32; 3] = [0.490, 0.827, 0.988]; // #7dd3fc кабина багги
const PULSEB: [f32; 3] = [0.878, 0.949, 0.996]; // #e0f2fe импульс тока
const PULSER: [f32; 3] = [0.996, 0.796, 0.796]; // #fecaca импульс вампира
const RINGC: [f32; 3] = [0.996, 0.843, 0.667]; // #fed7aa кольцо взрыва
const WARNB: [f32; 3] = [0.471, 0.208, 0.039]; // #78350a тёмная фаза маркера
const FUELY: [f32; 3] = [0.980, 0.800, 0.082]; // #facc15 нет топлива
const SMELT: [f32; 3] = [0.110, 0.039, 0.000]; // #1c0a00 зев плавильни
const STONE: [f32; 3] = [0.471, 0.443, 0.424]; // #78716c пыль сноса
const BONE: [f32; 3] = [0.906, 0.898, 0.894]; // #e7e5e4 ствол турели
const MINT: [f32; 3] = [0.733, 0.969, 0.816]; // #bbf7d0 очередь цеха
const NESTD: [f32; 3] = [0.102, 0.180, 0.020]; // #1a2e05 поры гнезда

// ── мелкие помощники ────────────────────────────────────────────────────────
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[])
}
fn f(v: &Value, i: usize) -> f32 {
    v[i].as_f64().unwrap_or(0.0) as f32
}
fn u(v: &Value, i: usize) -> u64 {
    v[i].as_u64().unwrap_or(0)
}
fn shade(c: [f32; 3], m: f32) -> [f32; 4] {
    [c[0] * m, c[1] * m, c[2] * m, 1.0]
}
fn dim_a(c: [f32; 3], m: f32, a: f32) -> [f32; 4] {
    [c[0] * m, c[1] * m, c[2] * m, a]
}
fn with_a(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}
fn team_col(team: u64) -> [f32; 3] {
    if team == 0 { SKY } else if team == 1 { RED } else { [0.518, 0.800, 0.086] }
}
fn light_at(bytes: &[u8], x: f32, y: f32) -> f32 {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    if tx < 0 || ty < 0 || tx >= MAP_W || ty >= MAP_H {
        return 0.0;
    }
    let n = (MAP_W * MAP_H) as usize;
    bytes[3 * n + ty as usize * MAP_W as usize + tx as usize] as f32 / 255.0
}
/// Дальность пролёта ЛЭП здания в тайлах (0 — не опора). Аналог SPAN из game.ts,
/// но из нативных BDEFS, а не дублированной таблицы.
fn span_of(kind: usize) -> f32 {
    if kind >= B_COUNT {
        0.0
    } else {
        BDEFS[kind].pylon.map(|p| p.0).unwrap_or(0.0)
    }
}
/// Прямая видимость для пролёта ЛЭП: все тайлы отрезка — пол. Порт los() из game.ts.
fn los(bytes: &[u8], ax: f32, ay: f32, bx: f32, by: f32) -> bool {
    let n = ((bx - ax).hypot(by - ay) * 3.0).ceil() as i32;
    for i in 0..=n {
        let t = if n > 0 { i as f32 / n as f32 } else { 0.0 };
        let (x, y) = ((ax + (bx - ax) * t).floor() as i32, (ay + (by - ay) * t).floor() as i32);
        if x < 0 || y < 0 || x >= MAP_W || y >= MAP_H {
            return false;
        }
        if bytes[(y * MAP_W + x) as usize] != FLOOR {
            return false;
        }
    }
    true
}
/// Предпросмотр возможности постройки для госта. Порт canPlace()+afford() из game.ts.
fn can_place(kind: usize, tx: i32, ty: i32, bytes: &[u8], blds: &[Value], stock: &[Value]) -> bool {
    if kind >= B_COUNT {
        return false;
    }
    let n = (MAP_W * MAP_H) as usize;
    if bytes.len() < 4 * n {
        return false;
    }
    let s = BDEFS[kind].size;
    let (mut ore, mut lava) = (false, false);
    for y in 0..s {
        for x in 0..s {
            let (xx, yy) = (tx + x, ty + y);
            if xx < 0 || yy < 0 || xx >= MAP_W || yy >= MAP_H {
                return false;
            }
            let i = (yy * MAP_W + xx) as usize;
            if bytes[i] != FLOOR || bytes[2 * n + i] == 0 {
                return false;
            }
            if bytes[n + i] == ORE_LAVA {
                lava = true;
            }
            if (1..=5).contains(&bytes[n + i]) {
                ore = true;
            }
            for b in blds {
                let bk = u(b, 1) as usize;
                if bk >= B_COUNT {
                    continue;
                }
                let bs = BDEFS[bk].size;
                let (bx, by) = (f(b, 3) as i32, f(b, 4) as i32);
                if xx >= bx && xx < bx + bs && yy >= by && yy < by + bs {
                    return false;
                }
            }
        }
    }
    if kind == 1 && !ore {
        return false;
    }
    if kind == 9 && !lava {
        return false;
    }
    if kind != 9 && lava {
        return false;
    }
    BDEFS[kind]
        .cost
        .iter()
        .all(|(it, nn)| stock.get(*it as usize).and_then(|v| v.as_u64()).unwrap_or(0) >= *nn as u64)
}
/// Точка на ломаной на расстоянии d от начала. Порт lineAt() из render.ts.
fn path_at(pts: &[(f32, f32)], mut d: f32) -> (f32, f32) {
    if pts.is_empty() {
        return (0.0, 0.0);
    }
    if pts.len() < 2 {
        return pts[0];
    }
    for k in 1..pts.len() {
        let (ax, ay) = pts[k - 1];
        let (bx, by) = pts[k];
        let l = (bx - ax).hypot(by - ay);
        if d <= l || k + 1 >= pts.len() {
            let t = if l > 0.0 { (d / l).min(1.0).max(0.0) } else { 0.0 };
            return (ax + (bx - ax) * t, ay + (by - ay) * t);
        }
        d -= l;
    }
    pts[0]
}
/// Точки конвейера из снапшота в мировых пикселях.
fn line_pts(l: &Value) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    if let Some(a) = l[5].as_array() {
        let mut i = 0;
        while i + 1 < a.len() {
            pts.push((
                a[i].as_f64().unwrap_or(0.0) as f32 * T,
                a[i + 1].as_f64().unwrap_or(0.0) as f32 * T,
            ));
            i += 2;
        }
    }
    pts
}
/// Бегущий пунктир направления потока на конвейере (штрих 6 через 16).
fn dashes(q: &mut Quads, pts: &[(f32, f32)], m: f32, col: [f32; 3], w: f32, speed: f32, t: f32) {
    let total: f32 = pts.windows(2).map(|s| (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1)).sum();
    if total <= 0.0 {
        return;
    }
    let mut d = -((t * speed) % 16.0);
    while d < total {
        let (a, b) = (d.max(0.0), (d + 6.0).min(total));
        if b > a + 0.01 {
            let (ax, ay) = path_at(pts, a);
            let (bx, by) = path_at(pts, b);
            q.line(ax, ay, bx, by, w, shade(col, m));
        }
        d += 16.0;
    }
}

// ── квады мира ───────────────────────────────────────────────────────────────
#[derive(Default)]
struct Quads {
    pos: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Quads {
    fn quad(&mut self, p: [[f32; 2]; 4], c: [f32; 4]) {
        let b = self.pos.len() as u32;
        for q in p {
            self.pos.push([q[0], -q[1], 0.0]);
            self.col.push(c);
        }
        self.idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) {
        self.quad([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], c);
    }
    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: [f32; 4]) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y, t, h, c);
        self.rect(x + w - t, y, t, h, c);
    }
    fn line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w: f32, c: [f32; 4]) {
        let d = (bx - ax).hypot(by - ay).max(0.001);
        let (nx, ny) = (-(by - ay) / d * w * 0.5, (bx - ax) / d * w * 0.5);
        self.quad(
            [[ax - nx, ay - ny], [bx - nx, by - ny], [bx + nx, by + ny], [ax + nx, ay + ny]],
            c,
        );
    }
    /// Треугольник двусторонний (обе намотки): глифы не задумываются о куллинге фейсов.
    fn tri(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], col: [f32; 4]) {
        let (x0, y0, x1, y1, x2, y2) = (a[0], -a[1], b[0], -b[1], c[0], -c[1]);
        let n = self.pos.len() as u32;
        self.pos.extend_from_slice(&[[x0, y0, 0.0], [x1, y1, 0.0], [x2, y2, 0.0]]);
        self.col.extend_from_slice(&[col, col, col]);
        self.idx.extend_from_slice(&[n, n + 1, n + 2, n, n + 2, n + 1]);
    }
    fn pie(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, c: [f32; 4]) {
        if r <= 0.0 {
            return;
        }
        let segs = (((a1 - a0).abs() / (2.0 * PI) * 24.0).ceil() as i32).max(2);
        for i in 0..segs {
            let b0 = a0 + (a1 - a0) * i as f32 / segs as f32;
            let b1 = a0 + (a1 - a0) * (i + 1) as f32 / segs as f32;
            self.tri([cx, cy], [cx + b0.cos() * r, cy + b0.sin() * r], [cx + b1.cos() * r, cy + b1.sin() * r], c);
        }
    }
    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: [f32; 4]) {
        self.pie(cx, cy, r, 0.0, 2.0 * PI, c);
    }
    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [f32; 4]) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let segs = 14;
        for i in 0..segs {
            let (b0, b1) = (i as f32 / segs as f32 * 2.0 * PI, (i + 1) as f32 / segs as f32 * 2.0 * PI);
            self.tri([cx, cy], [cx + b0.cos() * rx, cy + b0.sin() * ry], [cx + b1.cos() * rx, cy + b1.sin() * ry], c);
        }
    }
    fn ring(&mut self, cx: f32, cy: f32, r: f32, w: f32, c: [f32; 4]) {
        if r <= 0.0 || w <= 0.0 {
            return;
        }
        let segs = 20;
        let (ro, ri) = (r + w / 2.0, (r - w / 2.0).max(0.0));
        for i in 0..segs {
            let (a0, a1) = (i as f32 / segs as f32 * 2.0 * PI, (i + 1) as f32 / segs as f32 * 2.0 * PI);
            self.quad(
                [
                    [cx + a0.cos() * ro, cy + a0.sin() * ro],
                    [cx + a1.cos() * ro, cy + a1.sin() * ro],
                    [cx + a1.cos() * ri, cy + a1.sin() * ri],
                    [cx + a0.cos() * ri, cy + a0.sin() * ri],
                ],
                c,
            );
        }
    }
    fn rect_rot(&mut self, cx: f32, cy: f32, w: f32, h: f32, ang: f32, c: [f32; 4]) {
        let (co, si) = (ang.cos(), ang.sin());
        let corner = |lx: f32, ly: f32| [cx + lx * co - ly * si, cy + lx * si + ly * co];
        self.quad([corner(-w / 2.0, -h / 2.0), corner(w / 2.0, -h / 2.0), corner(w / 2.0, h / 2.0), corner(-w / 2.0, h / 2.0)], c);
    }
    fn dash_line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w: f32, c: [f32; 4], dash: f32, gap: f32) {
        let d = (bx - ax).hypot(by - ay);
        if d <= 0.0 {
            return;
        }
        let (dx, dy) = ((bx - ax) / d, (by - ay) / d);
        let mut s = 0.0;
        while s < d {
            let e = (s + dash).min(d);
            self.line(ax + dx * s, ay + dy * s, ax + dx * e, ay + dy * e, w, c);
            s = e + gap;
        }
    }
    fn dash_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 4], dash: f32, gap: f32) {
        self.dash_line(x, y, x + w, y, 2.0, c, dash, gap);
        self.dash_line(x + w, y, x + w, y + h, 2.0, c, dash, gap);
        self.dash_line(x + w, y + h, x, y + h, 2.0, c, dash, gap);
        self.dash_line(x, y + h, x, y, 2.0, c, dash, gap);
    }
    /// Квадратичная кривая Безье отрезками (провисание кабелей ЛЭП).
    fn qseg(&mut self, ax: f32, ay: f32, mx: f32, my: f32, bx: f32, by: f32, w: f32, c: [f32; 4]) {
        let segs = 8;
        let mut prev = (ax, ay);
        for i in 1..=segs {
            let uu = i as f32 / segs as f32;
            let qq = 1.0 - uu;
            let p = (qq * qq * ax + 2.0 * qq * uu * mx + uu * uu * bx, qq * qq * ay + 2.0 * qq * uu * my + uu * uu * by);
            self.line(prev.0, prev.1, p.0, p.1, w, c);
            prev = p;
        }
    }
}

// ── локальная система юнита (поворот корпусом по курсу) ──────────────────────
fn lpt(px: f32, py: f32, co: f32, si: f32, lx: f32, ly: f32) -> (f32, f32) {
    (px + lx * co - ly * si, py + lx * si + ly * co)
}
fn lrect(q: &mut Quads, px: f32, py: f32, co: f32, si: f32, lx: f32, ly: f32, w: f32, h: f32, c: [f32; 4]) {
    let (x0, y0) = lpt(px, py, co, si, lx, ly);
    let (x1, y1) = lpt(px, py, co, si, lx + w, ly);
    let (x2, y2) = lpt(px, py, co, si, lx + w, ly + h);
    let (x3, y3) = lpt(px, py, co, si, lx, ly + h);
    q.quad([[x0, y0], [x1, y1], [x2, y2], [x3, y3]], c);
}
fn ltri(q: &mut Quads, px: f32, py: f32, co: f32, si: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: [f32; 4]) {
    let pa = lpt(px, py, co, si, a.0, a.1);
    let pb = lpt(px, py, co, si, b.0, b.1);
    let pc = lpt(px, py, co, si, c.0, c.1);
    q.tri([pa.0, pa.1], [pb.0, pb.1], [pc.0, pc.1], col);
}
fn lquad(q: &mut Quads, px: f32, py: f32, co: f32, si: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), col: [f32; 4]) {
    let pa = lpt(px, py, co, si, a.0, a.1);
    let pb = lpt(px, py, co, si, b.0, b.1);
    let pc = lpt(px, py, co, si, c.0, c.1);
    let pd = lpt(px, py, co, si, d.0, d.1);
    q.quad([[pa.0, pa.1], [pb.0, pb.1], [pc.0, pc.1], [pd.0, pd.1]], col);
}
/// Веер от центра (0,0): правильные многоугольники и звёзды корпусов.
fn lfan_center(q: &mut Quads, px: f32, py: f32, co: f32, si: f32, pts: &[[f32; 2]], col: [f32; 4]) {
    let c0 = lpt(px, py, co, si, 0.0, 0.0);
    for i in 0..pts.len() {
        let p0 = lpt(px, py, co, si, pts[i][0], pts[i][1]);
        let p1 = lpt(px, py, co, si, pts[(i + 1) % pts.len()][0], pts[(i + 1) % pts.len()][1]);
        q.tri([c0.0, c0.1], [p0.0, p0.1], [p1.0, p1.1], col);
    }
}

// ── эффекты событий ──────────────────────────────────────────────────────────
struct Tracer { x0: f32, y0: f32, x1: f32, y1: f32, life: f32, flame: bool }
struct Part { x: f32, y: f32, vx: f32, vy: f32, life: f32, max: f32, size: f32, col: [f32; 3], glow: bool }
struct Ring { x: f32, y: f32, r: f32, life: f32, col: [f32; 3] }
#[derive(Resource, Default)]
pub struct Fx {
    tracers: Vec<Tracer>,
    parts: Vec<Part>,
    rings: Vec<Ring>,
    pub shake: f32,
    ev_tick: u64,
    rng: u32,
}
/// Сглаженные позиции юнитов между снапшотами (аналог upos из render.ts).
#[derive(Resource, Default)]
pub struct Upos {
    m: HashMap<u32, (f32, f32, f32)>,
}
impl Fx {
    /// Детерминированный ГПСЧ (xorshift): в эффектах не нужен настоящий rand,
    /// а новая зависимость ради искр — лишняя.
    fn rnd(&mut self) -> f32 {
        let mut x = self.rng;
        if x == 0 {
            x = 0x9e3779b9;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x >> 8) as f32) / 16777216.0
    }
    fn burst(&mut self, x: f32, y: f32, n: i32, col: [f32; 3], speed: f32, life: f32, size: f32, glow: bool) {
        for _ in 0..n {
            if self.parts.len() >= 700 {
                break;
            }
            let a = self.rnd() * 2.0 * PI;
            let sp = speed * (0.3 + self.rnd() * 0.7);
            let lf = life * (0.6 + self.rnd() * 0.7);
            let sz = size * (0.6 + self.rnd() * 0.8);
            self.parts.push(Part { x, y, vx: a.cos() * sp, vy: a.sin() * sp, life: lf, max: life, size: sz, col, glow });
        }
    }
    /// События ядра → трассеры/частицы/кольца/тряска. Порт onEvents() из render.ts.
    /// Коды ядра (sim.rs): 0 — выстрел, 1 — взрыв, 2 — бурение, 3 — производство, 5 — снос.
    pub fn on_events(&mut self, ev: &[Value], camx: f32, camy: f32, zoom: f32, vw: f32, vh: f32) {
        for e in ev {
            let k = e[0].as_u64().unwrap_or(99);
            let (x, y) = (f(e, 1) * T, f(e, 2) * T);
            let near = x > camx - 100.0 && x < camx + vw / zoom + 100.0 && y > camy - 100.0 && y < camy + vh / zoom + 100.0;
            match k {
                0 => {
                    let (x1, y1) = (f(e, 3) * T, f(e, 4) * T);
                    if !near {
                        continue;
                    }
                    let flame = f(e, 5) > 0.5;
                    self.tracers.push(Tracer { x0: x, y0: y, x1, y1, life: 0.12, flame });
                    if flame {
                        self.burst(x1, y1, 6, ORANGE, 120.0, 0.3, 4.0, true);
                    } else {
                        self.burst(x, y, 2, PALE, 90.0, 0.12, 2.0, true);
                    }
                }
                1 => {
                    let r = f(e, 3);
                    let r = if r > 0.0 { r } else { 1.0 };
                    if !near {
                        continue;
                    }
                    self.burst(x, y, (14.0 * r).round() as i32, ORANGE, 220.0 * r.sqrt(), 0.5, 3.5, true);
                    self.burst(x, y, (8.0 * r).round() as i32, PALE, 160.0 * r.sqrt(), 0.35, 2.5, true);
                    self.burst(x, y, (8.0 * r).round() as i32, GRAY, 70.0, 1.0, 5.0, false);
                    self.rings.push(Ring { x, y, r: 40.0 * r, life: 0.4, col: RINGC });
                    self.shake = (self.shake + 0.12 * r + 0.05).min(1.0);
                }
                2 => {
                    if near {
                        self.burst(x + 16.0, y + 16.0, 2, BULK, 80.0, 0.35, 2.5, false);
                    }
                }
                3 => {
                    if near {
                        self.burst(x, y, 10, YELLOW, 110.0, 0.4, 2.5, true);
                    }
                }
                5 => {
                    if near {
                        self.burst(x + 16.0, y + 16.0, 12, STONE, 90.0, 0.7, 4.0, false);
                    }
                }
                _ => {}
            }
        }
    }
    pub fn step(&mut self, dt: f32) {
        self.shake = (self.shake - dt * 1.8).max(0.0);
        for p in &mut self.parts {
            p.life -= dt;
            let d = 1.0 - (2.2 * dt).min(0.9);
            p.vx *= d;
            p.vy *= d;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.parts.retain(|p| p.life > 0.0);
        for t in &mut self.tracers {
            t.life -= dt;
        }
        self.tracers.retain(|t| t.life > 0.0);
        for r in &mut self.rings {
            r.life -= dt;
        }
        self.rings.retain(|r| r.life > 0.0);
    }
}

// ── глифы зданий ─────────────────────────────────────────────────────────────
/// Порт drawBuilding() из render.ts: x/y — левый верхний угол, s — сторона в px.
fn bld_glyph(q: &mut Quads, kind: usize, x: f32, y: f32, s: f32, cx: f32, cy: f32, t: f32, id: u64, dir: u64, on: bool, m: f32, col: [f32; 3]) {
    let c = |rgb: [f32; 3]| shade(rgb, m);
    let ca = |rgb: [f32; 3], a: f32| dim_a(rgb, m, a);
    match kind {
        0 => {
            let p = 0.6 + 0.4 * (t * 2.4).sin();
            q.circle(cx, cy, 20.0 + p * 3.0, ca(col, 0.5 + 0.5 * p));
            q.circle(cx, cy, 7.0, c(WHITE));
        }
        1 => {
            let ang = if on { t * 5.0 } else { 0.0 };
            q.rect_rot(cx, cy, 18.0, 4.0, ang, c(col));
            q.rect_rot(cx, cy, 4.0, 18.0, ang, c(col));
        }
        2 => {
            let fl = 0.5 + 0.5 * (t * 9.0 + id as f32).sin();
            q.rect(cx - 16.0, y + 10.0, 32.0, 30.0, c(SMELT));
            q.rect(cx - 13.0, y + 13.0, 26.0, 24.0, ca(ORANGE, 0.6 + 0.4 * fl));
            q.rect(cx - 8.0, y + 18.0 + fl * 3.0, 16.0, 10.0, c(PALE));
        }
        3 => {
            q.rect(cx - 12.0, cy - 12.0, 24.0, 24.0, c(col));
            q.rect(cx - 7.0, cy - 7.0, 14.0, 14.0, c(NAVY));
            for k in -1..=1 {
                let px = cx + k as f32 * 8.0 - 1.0;
                q.rect(px, cy - 18.0, 2.0, 5.0, c(col));
                q.rect(px, cy + 13.0, 2.0, 5.0, c(col));
            }
        }
        4 => {
            q.rect(x + 10.0, cy - 9.0, s - 20.0, 6.0, c(col));
            q.rect(x + 10.0, cy + 3.0, s - 20.0, 6.0, c(col));
            q.rect(cx - 4.0, y + 8.0, 8.0, s - 16.0, c(col));
        }
        5 => {
            for k in 0..3 {
                q.rect(x + 14.0 + k as f32 * 12.0, cy - 12.0, 7.0, 24.0, c(col));
            }
        }
        6 => {
            q.ring(cx, cy, 22.0, 6.0, c(col));
            q.rect(cx - 26.0, cy - 3.0, 52.0, 6.0, c(col));
            q.rect(cx - 3.0, cy - 26.0, 6.0, 52.0, c(col));
        }
        7 => {
            let (p0, p1, p2) = ([cx, y + 8.0], [cx + 18.0, y + s - 10.0], [cx - 18.0, y + s - 10.0]);
            q.tri(p0, p1, p2, ca(col, 0.35));
            q.line(p0[0], p0[1], p1[0], p1[1], 3.0, c(col));
            q.line(p1[0], p1[1], p2[0], p2[1], 3.0, c(col));
            q.line(p2[0], p2[1], p0[0], p0[1], 3.0, c(col));
        }
        8 => {
            // Молния: триангуляция веером от левой вершины.
            let (pa, pb, pf) = ([cx + 6.0, y + 8.0], [cx - 10.0, cy + 2.0], [cx + 1.0, cy - 4.0]);
            let (pc, pd, pe) = ([cx - 1.0, cy + 2.0], [cx - 6.0, y + s - 8.0], [cx + 10.0, cy - 4.0]);
            let cc = c(col);
            q.tri(pa, pb, pf, cc);
            q.tri(pb, pe, pf, cc);
            q.tri(pb, pc, pd, cc);
            q.tri(pb, pd, pe, cc);
        }
        9 | 10 => {
            let p = 0.5 + 0.5 * (t * 3.0 + id as f32).sin();
            q.circle(cx, cy, if kind == 10 { 30.0 } else { 22.0 }, ca(col, 0.5 + 0.5 * p));
            q.circle(cx, cy, 8.0 + p * 3.0, c(WHITE));
        }
        11 | 12 | 13 => {
            q.quad([[cx, y + 4.0], [x + s - 4.0, cy], [cx, y + s - 4.0], [x + 4.0, cy]], c(col));
        }
        14 => {
            q.circle(cx, cy, if on { 8.0 } else { 5.0 }, c(col));
            if on {
                q.circle(cx, cy, 14.0, ca(col, 0.3));
            }
        }
        15 => {
            q.circle(cx, cy, 8.0, c(col));
            let a = dir as f32 * PI / 4.0;
            q.line(cx, cy, cx + a.cos() * 14.0, cy + a.sin() * 14.0, 5.0, c(col));
        }
        16 | 17 => {
            q.circle(cx, cy, 15.0, c(col));
            q.rect(cx, cy - 4.0, 26.0, 8.0, c(BONE));
            q.circle(cx, cy, 6.0, c(col));
        }
        18 => {
            q.rect(x + 3.0, y + 3.0, s - 6.0, s - 6.0, c(BULK));
            q.line(x + 5.0, y + 5.0, x + s - 5.0, y + s - 5.0, 3.0, c(DARK));
            q.line(x + s - 5.0, y + 5.0, x + 5.0, y + s - 5.0, 3.0, c(DARK));
        }
        19 => {
            for i in 0..2 {
                for j in 0..2 {
                    q.rect(x + 8.0 + i as f32 * (s / 2.0 - 8.0), y + 8.0 + j as f32 * (s / 2.0 - 8.0), s / 2.0 - 12.0, s / 2.0 - 12.0, ca(col, 0.75));
                }
            }
        }
        20 => {
            q.rect(cx - 12.0, cy - 16.0, 24.0, 32.0, c(col));
            q.rect(cx - 5.0, cy - 21.0, 10.0, 5.0, c(col));
            q.rect(cx - 8.0, cy - 4.0, 16.0, 16.0, c(NAVY));
        }
        21 => {
            let p = 0.5 + 0.5 * (t * 8.0).sin();
            q.ring(cx, cy, 6.0 + p * 6.0, 4.0, c(RED));
            q.circle(cx, cy, 3.0, c(PULSER));
        }
        22 => {
            q.ellipse(cx, cy, 22.0, 16.0, c(OLIVE));
            for k in 0..4 {
                q.circle(cx - 14.0 + k as f32 * 9.0, cy + if k % 2 == 1 { 5.0 } else { -5.0 }, 4.0, c(NESTD));
            }
        }
        _ => {
            q.rect(x + s * 0.3, y + s * 0.3, s * 0.4, s * 0.4, c(col));
        }
    }
}

// ── глифы юнитов ─────────────────────────────────────────────────────────────
/// Порт drawUnit() из render.ts: px/py — сглаженная позиция, pang — курс.
fn unit_glyph(q: &mut Quads, kind: u64, team: u64, px: f32, py: f32, pang: f32, t: f32, id: u64,
              hp: f32, maxhp: f32, ammo: f32, fuel: f32, flags: u64, dig0: f32, dig1: f32, m: f32, sel: bool) {
    let big = kind == 2 || kind == 3;
    let (body, light_c) = if team == 0 { (OLIVE, LGREEN) } else if team == 1 { (MAROON, PINK) } else { (OLIVE_D, UNIT_N) };
    if flags & 1 != 0 {
        q.pie(px, py, 130.0, pang - 0.6, pang + 0.6, dim_a(if team == 0 { PALE } else { SABOT }, m, 0.10));
    }
    q.ellipse(px + 2.0, py + 4.0, if big { 16.0 } else { 10.0 }, if big { 11.0 } else { 7.0 }, with_a(BLACK, 0.35));
    let (co, si) = (pang.cos(), pang.sin());
    let c = |rgb: [f32; 3]| shade(rgb, m);
    match kind {
        0 => {
            lrect(q, px, py, co, si, -8.0, -7.0, 16.0, 14.0, c(BCOL[1]));
            ltri(q, px, py, co, si, (8.0, -5.0), (15.0, 0.0), (8.0, 5.0), c(DARK));
            if dig0 != 0.0 || dig1 != 0.0 {
                lrect(q, px, py, co, si, 12.0, -2.0, 4.0, 4.0, c(LIGHTY));
            }
        }
        1 => {
            lrect(q, px, py, co, si, -10.0, -7.0, 20.0, 4.0, c(BASE));
            lrect(q, px, py, co, si, -10.0, 3.0, 20.0, 4.0, c(BASE));
            lrect(q, px, py, co, si, -10.0, -4.0, 20.0, 8.0, c(body));
            lrect(q, px, py, co, si, 3.0, -3.0, 5.0, 6.0, c(ICE));
        }
        2 => {
            lrect(q, px, py, co, si, -14.0, -11.0, 28.0, 6.0, c(BASE));
            lrect(q, px, py, co, si, -14.0, 5.0, 28.0, 6.0, c(BASE));
            lrect(q, px, py, co, si, -14.0, -6.0, 28.0, 12.0, c(body));
            lrect(q, px, py, co, si, -14.0, -6.0, 28.0, 3.0, c(light_c));
            lrect(q, px, py, co, si, 0.0, -2.0, 20.0, 4.0, c(DARKER));
            q.circle(px, py, 7.0, c(body));
        }
        3 => {
            for (ax, ay, bx, by) in [(-8.0, -8.0, -14.0, -16.0), (-8.0, 8.0, -14.0, 16.0), (8.0, -8.0, 14.0, -16.0), (8.0, 8.0, 14.0, 16.0)] {
                let (x0, y0) = lpt(px, py, co, si, ax, ay);
                let (x1, y1) = lpt(px, py, co, si, bx, by);
                q.line(x0, y0, x1, y1, 5.0, c(BASE));
            }
            let mut oct = [[0.0; 2]; 8];
            for k in 0..8 {
                let a = k as f32 * 0.785 + 0.39;
                oct[k] = [a.cos() * 14.0, a.sin() * 14.0];
            }
            lfan_center(q, px, py, co, si, &oct, c(body));
            lrect(q, px, py, co, si, 0.0, -3.0, 24.0, 6.0, c(DARKER));
            q.circle(px, py, 6.0, c(light_c));
        }
        4 => {
            lquad(q, px, py, co, si, (13.0, 0.0), (-9.0, -8.0), (-5.0, 0.0), (-9.0, 8.0), c(BODYLINE));
            let ec = if (t * 8.0 + id as f32).sin() > 0.4 { RED } else { DARKRED };
            lrect(q, px, py, co, si, -3.0, -2.0, 4.0, 4.0, c(ec));
        }
        _ => {
            let mut star = [[0.0; 2]; 10];
            for k in 0..10 {
                let a = k as f32 * 0.628;
                let r = if k % 2 == 1 { 6.0 } else { 12.0 };
                star[k] = [a.cos() * r, a.sin() * r];
            }
            lfan_center(q, px, py, co, si, &star, c(OLIVE_D));
            lrect(q, px, py, co, si, 3.0, -2.0, 4.0, 4.0, c(RED));
        }
    }
    let w = if big { 28.0 } else { 22.0 };
    if hp < maxhp || sel {
        q.rect(px - w / 2.0, py - 22.0, w, 4.0, with_a(BLACK, 0.7));
        let qq = if maxhp > 0.0 { hp / maxhp } else { 0.0 };
        let hc = if qq > 0.5 { GREEN } else if qq > 0.25 { YELLOW } else { RED };
        q.rect(px - w / 2.0, py - 22.0, w * qq.max(0.0), 4.0, with_a(hc, 1.0));
    }
    if sel {
        q.ring(px, py, 17.0, 2.0, with_a(GREEN, 1.0));
    }
    // Маркеры вместо текстов «✖ патроны» / «⛽».
    if (1..=4).contains(&kind) {
        if ammo <= 0.0 {
            let bc = if (t * 6.0).sin() > 0.0 { RED } else { DARKRED };
            q.rect(px - 4.0, py - 32.0, 8.0, 8.0, with_a(bc, 1.0));
        } else if fuel <= 0.0 {
            q.rect(px - 4.0, py - 32.0, 8.0, 8.0, with_a(FUELY, 1.0));
        }
    }
    // Вражеский крот: пунктирное кольцо видимости стелса.
    if kind == 4 && team == 1 {
        for i in (0..12).step_by(2) {
            let (a0, a1) = (i as f32 / 12.0 * 2.0 * PI, (i + 1) as f32 / 12.0 * 2.0 * PI);
            q.line(px + a0.cos() * 14.0, py + a0.sin() * 14.0, px + a1.cos() * 14.0, py + a1.sin() * 14.0, 1.5, with_a(SABOT, 0.35));
        }
    }
}

// ── системы ──────────────────────────────────────────────────────────────────
/// Карта: текстура «тайл на пиксель» с породой, рудой и светом (тени считает ядро).
/// Плюс миникарта 128×128: рельеф, здания, юниты, рамка вида.
pub fn map_system(snap: Res<Snap>, h: Res<Handles>, mut images: ResMut<Assets<Image>>, view: Res<View2>, windows: Query<&Window>) {
    if !snap.t.is_finite() || snap.bytes.is_empty() || snap.t > 0.0 {
        return;
    }
    let n = (MAP_W * MAP_H) as usize;
    let b = &snap.bytes;
    // ── альбедо 1024×1024 (8×8 пикселей на тайл) — порт Renderer.updateTerrain ──
    {
        let Some(mut img) = images.get_mut(&h.map) else { return };
        // Bevy 0.20: у Image.data тип Option<Vec<u8>> (картинка может жить только на GPU).
        let data: &mut [u8] = img.data.as_mut().expect("map texture must have CPU-side pixels");
        let mw = MAP_W as usize;
        let aw = mw * 8;
        // Непрозрачная заливка прямоугольника.
        let fill = |d: &mut [u8], rx: usize, ry: usize, w: usize, h: usize, c: (u8, u8, u8)| {
            for yy in ry..ry + h {
                for xx in rx..rx + w {
                    let o = (yy * aw + xx) * 4;
                    d[o] = c.0; d[o + 1] = c.1; d[o + 2] = c.2; d[o + 3] = 255;
                }
            }
        };
        // Полупрозрачная заливка (эмуляция canvas fillStyle rgba поверх пикселя).
        let shade = |d: &mut [u8], rx: usize, ry: usize, w: usize, h: usize, c: (u8, u8, u8), a: f32| {
            for yy in ry..ry + h {
                for xx in rx..rx + w {
                    let o = (yy * aw + xx) * 4;
                    d[o] = (c.0 as f32 * a + d[o] as f32 * (1.0 - a)) as u8;
                    d[o + 1] = (c.1 as f32 * a + d[o + 1] as f32 * (1.0 - a)) as u8;
                    d[o + 2] = (c.2 as f32 * a + d[o + 2] as f32 * (1.0 - a)) as u8;
                }
            }
        };
        // ORE_COL из dvl_render.ts: ['', '#d97706', '#0f172a', '#f97316', '#67e8f9', '#e2e8f0', '#fb923c'].
        const ORE_RGB: [(u8, u8, u8); 7] = [(0, 0, 0), (217, 119, 6), (15, 23, 42), (249, 115, 22), (103, 232, 249), (226, 232, 240), (251, 146, 60)];
        for i in 0..n {
            let x = i % mw;
            let y = i / mw;
            let px = x * 8;
            let py = y * 8;
            if b[2 * n + i] == 0 {
                fill(data, px, py, 8, 8, (4, 5, 10));
                continue;
            }
            let r = b[i];
            let o = b[n + i];
            // Порт Renderer.hash — шум текстуры (бит-в-бит с JS не нужен).
            let mut hh = (x as i32).wrapping_mul(374761393).wrapping_add((y as i32).wrapping_mul(668265263));
            hh = (hh ^ ((hh as u32 >> 13) as i32)).wrapping_mul(1274126177);
            let nn = ((hh ^ ((hh as u32 >> 16) as i32)) as u32) % 1000;
            if r == FLOOR {
                if o == ORE_LAVA {
                    fill(data, px, py, 8, 8, (234, 88, 12));
                    fill(data, px + 2, py + 2, 3, 3, (253, 224, 71));
                    fill(data, px + 5, py + 5, 2, 2, (154, 52, 18));
                    continue;
                }
                let v = 44 + nn % 12;
                fill(data, px, py, 8, 8, ((v + 12) as u8, (v + 4) as u8, (v - 4) as u8));
                shade(data, px, py + 7, 8, 1, (0, 0, 0), 0.22);
                shade(data, px + 7, py, 1, 8, (0, 0, 0), 0.22);
                if nn > 900 {
                    shade(data, px + (nn % 5) as usize, py + (nn % 4) as usize, 2, 2, (0, 0, 0), 0.25);
                }
                if o > 0 {
                    let c = ORE_RGB[o as usize];
                    fill(data, px + 1, py + 1, 3, 3, c);
                    fill(data, px + 4, py + 4, 3, 2, c);
                    fill(data, px + 2, py + 5, 2, 2, c);
                }
            } else {
                let base = if r == SHALE {
                    (58 + nn % 8, 51 + nn % 7, 45 + nn % 6)
                } else if r == GRANITE {
                    (70 + nn % 8, 73 + nn % 8, 84 + nn % 8)
                } else {
                    (26 + nn % 6, 20 + nn % 5, 34 + nn % 8)
                };
                fill(data, px, py, 8, 8, (base.0 as u8, base.1 as u8, base.2 as u8));
                shade(data, px, py, 8, 1, (255, 255, 255), 0.07);
                shade(data, px, py, 1, 8, (255, 255, 255), 0.07);
                shade(data, px, py + 7, 8, 1, (0, 0, 0), 0.28);
                shade(data, px + 7, py, 1, 8, (0, 0, 0), 0.28);
                let below = if i + mw < n { b[i + mw] } else { SHALE };
                if below == FLOOR {
                    if r == OBSIDIAN {
                        shade(data, px, py + 5, 8, 3, (148, 163, 184), 0.22);
                    } else {
                        shade(data, px, py + 5, 8, 3, (255, 255, 255), 0.16);
                    }
                }
                if r == OBSIDIAN && nn > 820 {
                    shade(data, px + (nn % 6) as usize, py + (nn % 5) as usize, 1, 1, (192, 132, 252), 0.5);
                }
                if o > 0 {
                    let c = ORE_RGB[o as usize];
                    fill(data, px + 1, py + 2, 2, 2, c);
                    fill(data, px + 4, py + 1, 2, 2, c);
                    fill(data, px + 3, py + 4, 2, 2, c);
                    shade(data, px + 1, py + 2, 1, 1, (255, 255, 255), 0.35);
                    shade(data, px + 4, py + 1, 1, 1, (255, 255, 255), 0.35);
                }
            }
        }
    }
    // ── свет 256×256 (2×2 на тайл, linear-апскейл) — порт Renderer.updateLight ──
    // Спрайт висит ПОВЕРХ мешей (в вебе drawImage света идёт после юнитов).
    {
        let Some(mut limg) = images.get_mut(&h.light) else { return };
        let data: &mut [u8] = limg.data.as_mut().expect("light texture must have CPU-side pixels");
        let mw = MAP_W as usize;
        let lw = mw * 2;
        for i in 0..n {
            let l = b[3 * n + i] as f32 / 255.0;
            let vis = l.max(if b[2 * n + i] != 0 { 0.045 } else { 0.0 });
            let (r, g, bl, a) = (
                (5.0 + 250.0 * l) as u8,
                (7.0 + 205.0 * l) as u8,
                (16.0 + 150.0 * l) as u8,
                ((1.0 - vis) * 255.0) as u8,
            );
            let x = (i % mw) * 2;
            let y = (i / mw) * 2;
            for dy in 0..2 {
                for dx in 0..2 {
                    let o = ((y + dy) * lw + x + dx) * 4;
                    data[o] = r; data[o + 1] = g; data[o + 2] = bl; data[o + 3] = a;
                }
            }
        }
    }
    // ── миникарта (порт drawMinimap): та же раскладка пикселей, масштаб 1:1 ──
    let Ok(win) = windows.single() else { return };
    let Some(mut mini) = images.get_mut(&h.mini) else { return };
    let data = mini.data.as_mut().expect("minimap texture must have CPU-side pixels");
    for i in 0..n {
        let o = i * 4;
        if b[2 * n + i] == 0 {
            data[o] = 3;
            data[o + 1] = 4;
            data[o + 2] = 7;
            data[o + 3] = 255;
            continue;
        }
        let (r, oo) = (b[i], b[n + i]);
        let l = b[3 * n + i] as f32 / 255.0;
        let (rr, gg, bb) = if r == FLOOR {
            if oo == ORE_LAVA {
                (249, 115, 22)
            } else {
                ((60.0 + 120.0 * l) as u8, (52.0 + 90.0 * l) as u8, (44.0 + 50.0 * l) as u8)
            }
        } else {
            let cc = if r == SHALE { 70 } else if r == GRANITE { 92 } else { 38 };
            (cc, cc + if oo > 0 { 20 } else { 0 }, cc + if oo > 0 { 40 } else { 0 })
        };
        data[o] = rr;
        data[o + 1] = gg;
        data[o + 2] = bb;
        data[o + 3] = 255;
    }
    let mut px = |tx: i32, ty: i32, w: i32, h: i32, col: (u8, u8, u8)| {
        for yy in ty.max(0)..(ty + h).min(MAP_H) {
            for xx in tx.max(0)..(tx + w).min(MAP_W) {
                let o = (yy * MAP_W + xx) as usize * 4;
                data[o] = col.0;
                data[o + 1] = col.1;
                data[o + 2] = col.2;
            }
        }
    };
    for bld in arr(&snap.s, "blds") {
        let bk = u(bld, 1) as usize;
        let sz = if bk < B_COUNT { BDEFS[bk].size.max(2) } else { 2 };
        let col = match u(bld, 2) {
            0 => (56, 189, 248),
            1 => (239, 68, 68),
            _ => (132, 204, 22),
        };
        px(f(bld, 3) as i32, f(bld, 4) as i32, sz, sz, col);
    }
    for un in arr(&snap.s, "units") {
        let col = match u(un, 2) {
            0 => (190, 242, 100),
            1 => (254, 202, 202),
            _ => (253, 224, 71),
        };
        px(f(un, 3).round() as i32 - 1, f(un, 4).round() as i32 - 1, 3, 3, col);
    }
    let (vx, vy) = (view.x / T, view.y / T);
    let (vww, vhh) = (win.width() / view.zoom / T, win.height() / view.zoom / T);
    px(vx as i32, vy as i32, vww as i32, 1, (255, 255, 255));
    px(vx as i32, (vy + vhh) as i32, vww as i32, 1, (255, 255, 255));
    px(vx as i32, vy as i32, 1, vhh as i32, (255, 255, 255));
    px((vx + vww) as i32, vy as i32, 1, vhh as i32, (255, 255, 255));
}

/// Мир одним мешем: порядок слоёв как в render.ts (метки → линии → кабели →
/// здания → грузы → юниты → эффекты → оверлеи выбора/госта/рамок).
pub fn mesh_system(
    snap: Res<Snap>, h: Res<Handles>, view: Res<View2>, mode: Res<Mode>,
    mut meshes: ResMut<Assets<Mesh>>, time: Res<Time>, windows: Query<&Window>,
    mut fx: ResMut<Fx>, mut upos: ResMut<Upos>,
) {
    if snap.s.is_null() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let s = &snap.s;
    fx.step(dt);
    let (vw, vh) = windows.single().map(|w| (w.width(), w.height())).unwrap_or((800.0, 600.0));
    let tick = s["tick"].as_u64().unwrap_or(0);
    if tick != fx.ev_tick {
        fx.ev_tick = tick;
        fx.on_events(arr(s, "ev"), view.x, view.y, view.zoom, vw, vh);
    }
    let mut q = Quads::default();
    let lit = |x: f32, y: f32| -> f32 {
        let l = light_at(&snap.bytes, x / T, y / T);
        l.max(0.12)
    };
    // ── метки бурения ──
    for d in arr(s, "dig") {
        let i = d.as_u64().unwrap_or(0) as i32;
        let (x, y) = ((i % MAP_W) as f32 * T, (i / MAP_W) as f32 * T);
        let m = lit(x + T * 0.5, y + T * 0.5).max(0.35);
        q.rect(x + 2.0, y + 2.0, T - 4.0, T - 4.0, dim_a(ORANGE, m, 0.28));
        q.frame(x + 3.0, y + 3.0, T - 6.0, T - 6.0, 2.0, dim_a(ORANGE, m, 0.9));
    }
    // ── свободные конвейеры ──
    for l in arr(s, "lines") {
        let pts = line_pts(l);
        if pts.len() < 2 {
            continue;
        }
        let (team, tier, hp) = (u(l, 1), u(l, 2), f(l, 3));
        let enemy = team == TEAM_ENEMY as u64;
        let total: f32 = pts.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
        let (mdx, mdy) = path_at(&pts, total * 0.5);
        let m = lit(mdx, mdy);
        let (wo, wb) = if tier == 2 { (15.0, 11.0) } else { (12.0, 8.0) };
        for w in pts.windows(2) {
            q.line(w[0].0, w[0].1, w[1].0, w[1].1, wo, with_a(BLACK, 0.55));
        }
        let bc = if enemy { ENEMYLINE } else { BODYLINE };
        for w in pts.windows(2) {
            let mm = lit((w[0].0 + w[1].0) * 0.5, (w[0].1 + w[1].1) * 0.5);
            q.line(w[0].0, w[0].1, w[1].0, w[1].1, wb, shade(bc, mm));
        }
        let dc = if hp < 60.0 { SABOT } else if enemy { LINERED } else { BCOL[1] };
        dashes(&mut q, &pts, m, dc, 1.5, if tier == 2 { 60.0 } else { 40.0 }, t);
    }
    // ── ЛЭП: провисающие кабели с импульсами тока ──
    for cb in arr(s, "cables") {
        let (ax, ay, bx, by) = (f(cb, 0) * T, f(cb, 1) * T, f(cb, 2) * T, f(cb, 3) * T);
        let (load, cap) = (f(cb, 4), f(cb, 5));
        let ratio = if cap > 0.0 { load / cap } else { 0.0 };
        let (hot, siph, kindc) = (f(cb, 7), u(cb, 8) == 1, u(cb, 6));
        let m = lit((ax + bx) * 0.5, (ay + by) * 0.5).max(0.3);
        let d = (bx - ax).hypot(by - ay);
        let (mx, my) = ((ax + bx) / 2.0, (ay + by) / 2.0 + d * 0.07);
        let cc = if siph { RED } else if hot > 0.5 { BCOL[9] } else if ratio > 0.85 { YELLOW } else { CABLE };
        let w = if kindc == 0 { 2.5 } else { 1.2 };
        if kindc == 0 || siph || hot > 0.5 || ratio > 0.85 {
            q.qseg(ax, ay, mx, my, bx, by, w, shade(cc, m));
        } else {
            q.qseg(ax, ay, mx, my, bx, by, w, dim_a(cc, m, 0.55));
        }
        if kindc == 0 || siph {
            let n = ((d / 90.0).round() as i32).max(1);
            for k in 0..n {
                let uu = ((t * (if siph { -0.5 } else { 0.6 }) + k as f32 / n as f32) % 1.0 + 1.0) % 1.0;
                let qq = 1.0 - uu;
                let (pxx, pyy) = (qq * qq * ax + 2.0 * qq * uu * mx + uu * uu * bx, qq * qq * ay + 2.0 * qq * uu * my + uu * uu * by);
                q.circle(pxx, pyy, if siph { 3.0 } else { 2.0 }, shade(if siph { PULSER } else { PULSEB }, m));
            }
        }
    }
    // ── здания ──
    for b in arr(s, "blds") {
        let kind = u(b, 1) as usize;
        if kind >= B_COUNT {
            continue;
        }
        let team = u(b, 2);
        let sz = BDEFS[kind].size as f32;
        let (x, y) = (f(b, 3) * T, f(b, 4) * T);
        let ss = sz * T;
        let (cx, cy) = (x + ss / 2.0, y + ss / 2.0);
        let m = lit(cx, cy);
        let col = BCOL[kind];
        q.rect(x + 3.0, y + 5.0, ss, ss, with_a(BLACK, 0.4));
        q.rect(x, y, ss, ss, shade(BASE, m));
        q.rect(x + 2.0, y + 2.0, ss - 4.0, ss - 4.0, dim_a(col, m, 0.28));
        q.rect(x + 2.0, y + 2.0, ss - 4.0, 3.0, dim_a(WHITE, m, 0.1));
        let on = f(b, 8) > 0.3 || kind == 0 || kind == 18 || kind == 19 || kind == 11 || kind == 12;
        let gc = if on { col } else { GRAY };
        bld_glyph(&mut q, kind, x, y, ss, cx, cy, t, u(b, 0), u(b, 5), on, m, gc);
        q.rect(x, y - 3.0, ss, 3.0, shade(team_col(team), m.max(0.4)));
        let prog = f(b, 10);
        if prog > 0.0 && prog < 1.0 && kind != 0 {
            q.rect(x + 3.0, y + ss - 8.0, ss - 6.0, 5.0, shade(DARKER, m));
            q.rect(x + 3.0, y + ss - 8.0, (ss - 6.0) * prog, 5.0, shade(GOLD, m));
        }
        if kind == 16 || kind == 17 {
            let ammo = f(b, 11);
            let cap = if kind == 17 { 40.0 } else { 30.0 };
            q.rect(x + 3.0, y + ss - 8.0, ss - 6.0, 5.0, shade(DARKER, m));
            let ac = if ammo > 0.0 { RED } else { DARKRED };
            q.rect(x + 3.0, y + ss - 8.0, (ss - 6.0) * (ammo / cap).min(1.0).max(0.0), 5.0, shade(ac, m));
        }
        let (hp, maxhp) = (f(b, 6), f(b, 7));
        if hp < maxhp {
            let w = ss - 8.0;
            q.rect(cx - w / 2.0, y - 10.0, w, 5.0, with_a(BLACK, 0.7));
            let qq = if maxhp > 0.0 { hp / maxhp } else { 0.0 };
            let hc = if qq > 0.5 { GREEN } else if qq > 0.25 { YELLOW } else { RED };
            q.rect(cx - w / 2.0, y - 10.0, w * qq.max(0.0), 5.0, with_a(hc, 1.0));
        }
        // Маркеры вместо текстовых иконок веба (⚡/✖/очередь).
        let power_warn = f(b, 8) <= 0.3 && ![0, 11, 12, 18, 19, 21, 22].contains(&kind);
        if power_warn {
            let bc = if (t * 6.0).sin() > 0.0 { YELLOW } else { WARNB };
            q.rect(cx - 5.0, y - 24.0, 10.0, 10.0, with_a(bc, 1.0));
        }
        if (kind == 16 || kind == 17) && f(b, 11) <= 0.0 {
            let bc = if (t * 6.0 + 1.0).sin() > 0.0 { RED } else { DARKRED };
            q.rect(cx - 5.0, y - 36.0, 10.0, 10.0, with_a(bc, 1.0));
        }
        if kind == 6 && team == TEAM_PLAYER as u64 && b[15].as_array().map(|a| a.len()).unwrap_or(0) > 0 {
            q.rect(cx - 4.0, y + ss + 6.0, 8.0, 8.0, with_a(MINT, 1.0));
        }
        if u(b, 0) == mode.sel_bld as u64 {
            q.dash_rect(x - 4.0, y - 4.0, ss + 8.0, ss + 8.0, with_a(GREEN, 1.0), 6.0, 4.0);
        }
    }
    // ── грузы на линиях ──
    for l in arr(s, "lines") {
        let pts = line_pts(l);
        if pts.len() < 2 {
            continue;
        }
        if let Some(items) = l[6].as_array() {
            for it in items {
                let (ii, off) = (u(it, 0) as usize % ITEM_COL.len(), f(it, 1) * T);
                let (ix, iy) = path_at(&pts, off);
                let m = lit(ix, iy);
                q.rect(ix - 5.0, iy - 3.0, 11.0, 9.0, with_a(BLACK, 0.5));
                q.rect(ix - 4.0, iy - 4.0, 9.0, 7.0, shade(ITEM_COL[ii], m));
                q.rect(ix - 4.0, iy - 4.0, 9.0, 2.0, dim_a(WHITE, m, 0.45));
            }
        }
    }
    // ── юниты (позиции сглажены между снапшотами) ──
    let mut seen: Vec<u32> = Vec::new();
    for uu in arr(s, "units") {
        let id = u(uu, 0) as u32;
        let (tx_, ty_, ang) = (f(uu, 3) * T, f(uu, 4) * T, f(uu, 5));
        let e = upos.m.entry(id).or_insert((tx_, ty_, ang));
        let k = (dt * 14.0).min(1.0);
        e.0 += (tx_ - e.0) * k;
        e.1 += (ty_ - e.1) * k;
        let mut da = ang - e.2;
        while da > PI {
            da -= 2.0 * PI;
        }
        while da < -PI {
            da += 2.0 * PI;
        }
        e.2 += da * k;
        let (px, py, pang) = *e;
        seen.push(id);
        let m = lit(px, py);
        unit_glyph(&mut q, u(uu, 1), u(uu, 2), px, py, pang, t, id as u64, f(uu, 6), f(uu, 7), f(uu, 8), f(uu, 9), u(uu, 10), f(uu, 12), f(uu, 13), m, mode.sel_units.contains(&id));
    }
    upos.m.retain(|id, _| seen.contains(id));
    // ── трассеры, частицы, кольца ──
    for tr in &fx.tracers {
        let a = (tr.life * 10.0).min(1.0);
        q.line(tr.x0, tr.y0, tr.x1, tr.y1, if tr.flame { 5.0 } else { 2.0 }, with_a(if tr.flame { ORANGE } else { PALE }, a));
    }
    for p in &fx.parts {
        let k = (p.life / p.max).max(0.0);
        if p.glow {
            q.circle(p.x, p.y, p.size * (0.5 + 0.5 * k), with_a(p.col, k));
        } else {
            q.rect(p.x - p.size / 2.0, p.y - p.size / 2.0, p.size, p.size, with_a(p.col, k * 0.7));
        }
    }
    for r in &fx.rings {
        let k = (r.life / 0.4).max(0.0);
        q.ring(r.x, r.y, r.r * (1.0 - k), 3.0 * k + 1.0, with_a(r.col, k));
    }
    // ── оверлеи: источник логистики ──
    if mode.kind == 2 && (!mode.logi_src.is_empty() || mode.sel_bld != 0) {
        let mut srcs = mode.logi_src.clone();
        if mode.sel_bld != 0 && !srcs.contains(&mode.sel_bld) { srcs.push(mode.sel_bld); }
        for src in srcs {
            if let Some(b) = arr(s, "blds").iter().find(|b| u(b, 0) == src as u64) {
                let bk = u(b, 1) as usize;
                if bk < B_COUNT {
                    let ss = BDEFS[bk].size as f32 * T;
                    let (bx, by) = (f(b, 3) * T, f(b, 4) * T);
                    q.frame(bx - 3.0, by - 3.0, ss + 6.0, ss + 6.0, 2.0, with_a(SKY, 1.0));
                    q.dash_line(bx + ss / 2.0, by + ss / 2.0, mode.mouse.0, mode.mouse.1, 2.0, with_a(SKY, 0.8), 5.0, 5.0);
                }
            }
        }
    }
    // ── оверлеи: гост развёртывания схемы ──
    if mode.placing_schem >= 0 {
        if let Some(sc) = s["schems"].as_array().and_then(|a| a.get(mode.placing_schem as usize)) {
            let (w, h) = (sc["w"].as_f64().unwrap_or(1.0) as f32 * T, sc["h"].as_f64().unwrap_or(1.0) as f32 * T);
            let (gx, gy) = ((mode.mouse.0 / T).floor() * T - w * 0.5, (mode.mouse.1 / T).floor() * T - h * 0.5);
            q.rect(gx, gy, w, h, with_a(SKY, 0.18));
            q.frame(gx, gy, w, h, 2.0, with_a(SKY, 1.0));
        }
    }
    // ── оверлеи: гост постройки и предпросмотр пролётов ЛЭП ──
    if mode.kind == 3 && mode.build >= 0 && (mode.build as usize) < B_COUNT && !snap.bytes.is_empty() {
        let kind = mode.build as usize;
        let sz = BDEFS[kind].size;
        let gx = (mode.mouse.0 / T).floor() as i32 - (sz - 1) / 2;
        let gy = (mode.mouse.1 / T).floor() as i32 - (sz - 1) / 2;
        let ok = can_place(kind, gx, gy, &snap.bytes, arr(s, "blds"), arr(s, "stock"));
        let (px, py, ss) = (gx as f32 * T, gy as f32 * T, sz as f32 * T);
        let gc = if ok { GREEN } else { RED };
        q.rect(px, py, ss, ss, with_a(gc, 0.28));
        q.frame(px, py, ss, ss, 2.0, with_a(gc, 1.0));
        if kind == 15 {
            let a = mode.dir as f32 * PI / 4.0;
            q.line(px + ss / 2.0, py + ss / 2.0, px + ss / 2.0 + a.cos() * 160.0, py + ss / 2.0 + a.sin() * 160.0, 3.0, with_a(LIGHTY, 1.0));
        }
        let span = span_of(kind);
        if span > 0.0 {
            let (ax, ay) = (gx as f32 + sz as f32 / 2.0, gy as f32 + sz as f32 / 2.0);
            for b in arr(s, "blds") {
                if u(b, 2) != TEAM_PLAYER as u64 {
                    continue;
                }
                let bk = u(b, 1) as usize;
                if bk >= B_COUNT {
                    continue;
                }
                let bs = span_of(bk);
                if bs <= 0.0 {
                    continue;
                }
                let (bx, by) = (f(b, 3) + BDEFS[bk].size as f32 / 2.0, f(b, 4) + BDEFS[bk].size as f32 / 2.0);
                let d = (bx - ax).hypot(by - ay);
                if d < 30.0 {
                    let ok = d <= span.min(bs) && los(&snap.bytes, ax, ay, bx, by);
                    if ok {
                        q.line(ax * T, ay * T, bx * T, by * T, 2.5, with_a(GREEN, 1.0));
                    } else {
                        q.dash_line(ax * T, ay * T, bx * T, by * T, 2.5, with_a(RED, 1.0), 6.0, 5.0);
                    }
                }
            }
        }
    }
    // ── оверлеи: рамка drag (цвет по режиму) ──
    if let Some((x0, y0)) = mode.drag {
        let (ax, bx) = (x0.min(mode.mouse.0), x0.max(mode.mouse.0));
        let (ay, by) = (y0.min(mode.mouse.1), y0.max(mode.mouse.1));
        let rc = match mode.kind {
            1 => ORANGE,
            2 | 4 => SKY,
            _ => GREEN,
        };
        q.rect(ax, ay, bx - ax, by - ay, with_a(rc, 0.14));
        q.dash_rect(ax, ay, bx - ax, by - ay, with_a(rc, 1.0), 7.0, 5.0);
    }
    let Some(mut mesh) = meshes.get_mut(&h.world) else { return };
    *mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, q.pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, q.col);
    mesh.insert_indices(Indices::U32(q.idx));
}
