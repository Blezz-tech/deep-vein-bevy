//! Карта подземелья: породы, жилы, метки бурения, свет, поиск пути.
use crate::defs::*;
use noise::{NoiseFn, Perlin};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub struct Map {
    pub rock: Vec<u8>,
    pub ore: Vec<u8>,
    pub dig: Vec<u8>,
    pub explored: Vec<u8>,
    pub seen: Vec<u8>,
    pub light: Vec<f32>,
    pub occ: Vec<u32>,
    g: Vec<f32>,
    came: Vec<i32>,
    closed: Vec<u8>,
    pub nests: Vec<(i32, i32)>,
}

pub fn idx(x: i32, y: i32) -> usize { (y * MAP_W + x) as usize }
pub fn inside(x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < MAP_W && y < MAP_H }

impl Map {
    pub fn new(seed: u32) -> Map {
        let n = (MAP_W * MAP_H) as usize;
        let mut m = Map {
            rock: vec![SHALE; n], ore: vec![0; n], dig: vec![0; n], explored: vec![0; n], seen: vec![0; n],
            light: vec![0.0; n], occ: vec![0; n], g: vec![0.0; n], came: vec![-1; n], closed: vec![0; n],
            nests: Vec::new(),
        };
        m.generate(seed);
        m
    }

    pub fn open(&self, x: i32, y: i32) -> bool { inside(x, y) && self.rock[idx(x, y)] == FLOOR }
    pub fn walkable(&self, x: i32, y: i32) -> bool {
        inside(x, y) && { let i = idx(x, y); self.rock[i] == FLOOR && self.ore[i] != ORE_LAVA && self.occ[i] == 0 }
    }
    pub fn light_at(&self, x: f32, y: f32) -> f32 {
        let tx = x.floor() as i32; let ty = y.floor() as i32;
        if inside(tx, ty) { self.light[idx(tx, ty)] } else { 0.0 }
    }
    pub fn seen_at(&self, x: f32, y: f32) -> bool {
        let tx = x.floor() as i32; let ty = y.floor() as i32;
        inside(tx, ty) && self.seen[idx(tx, ty)] == 1
    }

    // ── Генерация ─────────────────────────────────────────────────────────────
    fn generate(&mut self, seed: u32) {
        let n1 = Perlin::new(seed);
        let n2 = Perlin::new(seed.wrapping_add(11));
        let n3 = Perlin::new(seed.wrapping_add(23));
        let n4 = Perlin::new(seed.wrapping_add(37));
        let ni = Perlin::new(seed.wrapping_add(41));
        let nc = Perlin::new(seed.wrapping_add(53));
        let nu = Perlin::new(seed.wrapping_add(67));
        let nr = Perlin::new(seed.wrapping_add(79));
        let nt = Perlin::new(seed.wrapping_add(97));
        let pc = (16.0, (MAP_H - 17) as f32);
        let ec = ((MAP_W - 17) as f32, 16.0);
        let start_d = |x: f32, y: f32| -> f32 {
            ((x - pc.0).powi(2) + (y - pc.1).powi(2)).sqrt().min(((x - ec.0).powi(2) + (y - ec.1).powi(2)).sqrt())
        };
        // крупные каверны
        let caverns: [(f32, f32, f32); 7] = [
            (64.0, 64.0, 11.0), (40.0, 40.0, 8.0), (88.0, 88.0, 8.0), (44.0, 84.0, 6.5), (84.0, 44.0, 6.5),
            (64.0, 26.0, 5.5), (64.0, 101.0, 5.5),
        ];
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let fx = x as f64; let fy = y as f64;
                let hard = n1.get([fx / 17.0, fy / 17.0]);
                let cave = n2.get([fx / 13.0, fy / 13.0]);
                let obs = n3.get([fx / 9.0, fy / 9.0]);
                let sd = start_d(x as f32, y as f32);
                let mut rock = if obs > 0.56 && sd > 16.0 { OBSIDIAN } else if hard > 0.22 && sd > 9.0 { GRANITE } else { SHALE };
                if sd > 22.0 && cave > 0.5 { rock = FLOOR; }
                for c in caverns.iter() {
                    let d = ((x as f32 - c.0).powi(2) + (y as f32 - c.1).powi(2)).sqrt() / c.2;
                    if d < 0.8 + 0.35 * n4.get([fx / 5.0, fy / 5.0]) as f32 { rock = FLOOR; }
                }
                if sd <= 22.0 && rock == FLOOR && start_d(x as f32, y as f32) > 0.0 { rock = SHALE; }
                let i = idx(x, y);
                self.rock[i] = rock;
                if rock != FLOOR && rock != OBSIDIAN {
                    let o = if nt.get([fx / 7.0, fy / 7.0]) > 0.6 && obs > 0.3 { ORE_TITAN }
                        else if nr.get([fx / 8.0, fy / 8.0]) > 0.55 && rock == GRANITE { ORE_CRYSTAL }
                        else if nu.get([fx / 9.0, fy / 9.0]) > 0.5 { ORE_COPPER }
                        else if nc.get([fx / 10.0, fy / 10.0]) > 0.44 { ORE_COAL }
                        else if ni.get([fx / 11.0, fy / 11.0]) > 0.4 { ORE_IRON } else { 0 };
                    self.ore[i] = o;
                }
            }
        }
        // стартовые каверны — изолированные, с гарантированными жилами
        for (cx, cy, mir) in [(pc.0, pc.1, false), (ec.0, ec.1, true)] {
            let (rx, ry) = (8.5f32, 7.0f32);
            for y in (cy as i32 - 10)..=(cy as i32 + 10) {
                for x in (cx as i32 - 11)..=(cx as i32 + 11) {
                    if !inside(x, y) { continue; }
                    let d = (((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2)).sqrt();
                    if d < 1.0 + 0.18 * n4.get([x as f64 / 3.0, y as f64 / 3.0]) as f32 {
                        let i = idx(x, y);
                        self.rock[i] = FLOOR; self.ore[i] = 0;
                    }
                }
            }
            let put = |m: &mut Map, dx: i32, dy: i32, w: i32, h: i32, o: u8, floor: bool| {
                for yy in 0..h { for xx in 0..w {
                    let (mut x, mut y) = (cx as i32 + dx + xx, cy as i32 + dy + yy);
                    if mir { x = MAP_W - 1 - x; y = MAP_H - 1 - y; }
                    if !inside(x, y) { continue; }
                    let i = idx(x, y);
                    m.rock[i] = if floor { FLOOR } else { SHALE };
                    m.ore[i] = o;
                } }
            };
            // руда прямо в каверне — первые буры
            put(self, 5, -1, 2, 1, ORE_IRON, true);
            put(self, 1, -5, 2, 1, ORE_COAL, true);
            put(self, -5, 2, 1, 2, ORE_IRON, true);
            // жилы в стенах
            put(self, 10, -3, 3, 2, ORE_IRON, false);
            put(self, 4, -10, 2, 3, ORE_IRON, false);
            put(self, -10, -5, 3, 2, ORE_COAL, false);
            put(self, -9, 6, 2, 3, ORE_COAL, false);
            // скрытые награды — видны только после проходки
            put(self, 13, -9, 2, 2, ORE_COPPER, false);
            put(self, -4, -12, 2, 2, ORE_CRYSTAL, false);
            put(self, 14, 4, 2, 2, ORE_COPPER, false);
        }
        // лава
        for (lx, ly, r) in [(64, 66, 2.2f32), (40, 41, 1.6), (88, 87, 1.6), (45, 84, 1.3), (83, 44, 1.3)].iter() {
            for y in (*ly as f32 - r - 1.0) as i32..=(*ly as f32 + r + 1.0) as i32 {
                for x in (*lx as f32 - r - 1.0) as i32..=(*lx as f32 + r + 1.0) as i32 {
                    if !inside(x, y) { continue; }
                    let i = idx(x, y);
                    if ((x as f32 - *lx as f32).powi(2) + (y as f32 - *ly as f32).powi(2)).sqrt() <= *r {
                        self.rock[i] = FLOOR; self.ore[i] = ORE_LAVA;
                    } else if self.rock[i] == FLOOR {
                        self.ore[i] = 0;
                    } else { self.ore[i] = 0; }
                }
            }
        }
        // гнёзда слепых тварей — спрятаны в породе
        for (nx, ny) in [(30, 62), (98, 66), (62, 32), (66, 96), (50, 58)].iter() {
            for y in (ny - 2)..=(ny + 2) {
                for x in (nx - 2)..=(nx + 2) {
                    if !inside(x, y) { continue; }
                    let i = idx(x, y);
                    if x.abs_diff(*nx) <= 1 && y.abs_diff(*ny) <= 1 { self.rock[i] = FLOOR; self.ore[i] = 0; }
                    else { self.rock[i] = SHALE; self.ore[i] = 0; }
                }
            }
            self.nests.push((*nx, *ny));
        }
        // рамка карты — неразрушимая
        for x in 0..MAP_W { self.rock[idx(x, 0)] = OBSIDIAN; self.rock[idx(x, MAP_H - 1)] = OBSIDIAN; }
        for y in 0..MAP_H { self.rock[idx(0, y)] = OBSIDIAN; self.rock[idx(MAP_W - 1, y)] = OBSIDIAN; }
    }

    // ── Поиск пути (A*, 8 направлений) ────────────────────────────────────────
    fn cost(&self, x: i32, y: i32, bore: bool, granite: bool) -> Option<f32> {
        let i = idx(x, y);
        if self.rock[i] == FLOOR {
            if self.ore[i] == ORE_LAVA { None } else if self.occ[i] == 0 { Some(1.0) } else if bore { Some(6.0) } else { None }
        } else if bore {
            match self.rock[i] { SHALE => Some(14.0), GRANITE if granite => Some(70.0), _ => None }
        } else { None }
    }

    /// Путь от (sx,sy) до клетки в радиусе goal_r от (gx,gy). bore — разрешить бурение породы.
    pub fn astar(&mut self, sx: i32, sy: i32, gx: i32, gy: i32, bore: bool, granite: bool, goal_r: i32) -> Option<Vec<(i32, i32)>> {
        if !inside(sx, sy) || !inside(gx, gy) { return None; }
        self.g.fill(f32::INFINITY);
        self.came.fill(-1);
        self.closed.fill(0);
        let start = idx(sx, sy);
        self.g[start] = 0.0;
        let mut heap: BinaryHeap<Reverse<(i32, i32)>> = BinaryHeap::new();
        heap.push(Reverse((0, start as i32)));
        let mut found = usize::MAX;
        const D: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        while let Some(Reverse((_, cur))) = heap.pop() {
            let cur = cur as usize;
            if self.closed[cur] == 1 { continue; }
            self.closed[cur] = 1;
            let cx = (cur as i32) % MAP_W; let cy = (cur as i32) / MAP_W;
            if (cx - gx).abs() <= goal_r && (cy - gy).abs() <= goal_r { found = cur; break; }
            for (dx, dy) in D.iter() {
                let nx = cx + dx; let ny = cy + dy;
                if !inside(nx, ny) { continue; }
                let ni = idx(nx, ny);
                if self.closed[ni] == 1 { continue; }
                if *dx != 0 && *dy != 0 && (self.cost(cx + dx, cy, bore, granite).is_none() || self.cost(cx, cy + dy, bore, granite).is_none()) { continue; }
                let Some(c) = self.cost(nx, ny, bore, granite) else { continue };
                let ng = self.g[cur] + c * if *dx != 0 && *dy != 0 { 1.414 } else { 1.0 };
                if ng < self.g[ni] {
                    self.g[ni] = ng; self.came[ni] = cur as i32;
                    let ax = (nx - gx).abs(); let ay = (ny - gy).abs();
                    let h = (ax.max(ay) as f32 + 0.414 * ax.min(ay) as f32) * if bore { 1.6 } else { 1.15 };
                    heap.push(Reverse((((ng + h) * 16.0) as i32, ni as i32)));
                }
            }
        }
        if found == usize::MAX { return None; }
        let mut path = Vec::new();
        let mut c = found as i32;
        while c >= 0 {
            path.push(((c % MAP_W), (c / MAP_W)));
            if c as usize == start { break; }
            c = self.came[c as usize];
        }
        path.reverse();
        Some(path)
    }

    /// Прямая видимость по открытым клеткам (для кабелей и сплайнов).
    pub fn los(&self, x0: f32, y0: f32, x1: f32, y1: f32, avoid_occ: bool) -> bool {
        let d = (x1 - x0).hypot(y1 - y0).max(0.001);
        let steps = (d * 2.5) as i32 + 1;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (x0 + (x1 - x0) * t).floor() as i32;
            let y = (y0 + (y1 - y0) * t).floor() as i32;
            if !inside(x, y) { return false; }
            let k = idx(x, y);
            if self.rock[k] != FLOOR || self.ore[k] == ORE_LAVA { return false; }
            if avoid_occ && self.occ[k] != 0 { return false; }
        }
        true
    }

    // ── Свет: лучи по тайлам, тени от стен ────────────────────────────────────
    pub fn cast(&mut self, x: f32, y: f32, r: f32, inten: f32, cone: Option<(f32, f32)>, mark_seen: bool) {
        let n = ((r * 12.0) as usize).clamp(14, 200);
        for i in 0..n {
            let ang = match cone {
                Some((a, half)) => a + ((i as f32 / (n - 1).max(1) as f32) - 0.5) * 2.0 * half,
                None => (i as f32 / n as f32) * std::f32::consts::TAU,
            };
            let (dx, dy) = (ang.cos(), ang.sin());
            let mut cx = x; let mut cy = y; let mut t = 0.0;
            while t < r {
                cx += dx * 0.5; cy += dy * 0.5; t += 0.5;
                let tx = cx.floor() as i32; let ty = cy.floor() as i32;
                if !inside(tx, ty) { break; }
                let k = idx(tx, ty);
                let v = inten * (1.0 - t / r).max(0.0).powf(0.7);
                if v > self.light[k] { self.light[k] = v; }
                if mark_seen { self.seen[k] = 1; self.explored[k] = 1; }
                if self.rock[k] != FLOOR { break; }
            }
        }
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        if inside(tx, ty) {
            let k = idx(tx, ty);
            if inten > self.light[k] { self.light[k] = inten; }
            if mark_seen { self.seen[k] = 1; self.explored[k] = 1; }
        }
    }

    pub fn reveal(&mut self, tx: i32, ty: i32, r: i32) {
        for y in (ty - r)..=(ty + r) {
            for x in (tx - r)..=(tx + r) {
                if inside(x, y) { let k = idx(x, y); self.seen[k] = 1; self.explored[k] = 1; }
            }
        }
    }
}

/// Сглаживание: string-pulling по прямой видимости + два прохода Чайкина.
pub fn smooth(map: &Map, pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if pts.len() <= 2 { return pts.to_vec(); }
    let mut out: Vec<(f32, f32)> = vec![pts[0]];
    let mut i = 1usize;
    let last = pts.len() - 2;
    out.push(pts[1]);
    while i < last {
        let mut j = last;
        while j > i + 1 {
            if map.los(pts[i].0, pts[i].1, pts[j].0, pts[j].1, true) { break; }
            j -= 1;
        }
        out.push(pts[j]);
        i = j;
    }
    out.push(pts[pts.len() - 1]);
    let mut cur = out;
    for _ in 0..2 {
        let mut nx: Vec<(f32, f32)> = Vec::with_capacity(cur.len() * 2);
        nx.push(cur[0]);
        for k in 0..cur.len() - 1 {
            let (a, b) = (cur[k], cur[k + 1]);
            nx.push((a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25));
            nx.push((a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75));
        }
        nx.push(cur[cur.len() - 1]);
        cur = nx;
    }
    cur
}
