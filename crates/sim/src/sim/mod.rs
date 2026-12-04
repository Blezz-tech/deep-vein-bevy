//! Deep Vein Logistics — детерминированная симуляция (60 тиков/с).
//! Никакого рендера: Bevy-оболочка и WASM-мост дёргают tick(), команды и снимок состояния.
use crate::defs::*;
use crate::map::{idx, inside, Map};
use petgraph::graph::{NodeIndex, UnGraph};
use std::collections::{BTreeMap, BTreeSet};

mod ai;
mod combat;
mod logistics;
mod power;
mod production;
mod schem;
mod units;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order { None, Move(f32, f32), Attack(f32, f32), Dig, Siphon(u32), Mine(u32) }

#[derive(Clone)]
pub struct Building {
    pub id: u32, pub kind: B, pub team: u8, pub tx: i32, pub ty: i32, pub size: i32, pub dir: u8,
    pub hp: f32, pub eff: f32, pub online: bool,
    pub inb: [u32; ITEM_COUNT], pub outb: [u32; ITEM_COUNT],
    pub prog: f32, pub recipe: i32, pub fuel: f32, pub ammo: f32, pub cd: f32, pub aim: f32,
    pub queue: Vec<U>, pub want: Vec<(Item, u32)>, pub siphon_from: u32, pub age: f32, pub dead: bool,
}
impl Building {
    pub fn cx(&self) -> f32 { self.tx as f32 + self.size as f32 / 2.0 }
    pub fn cy(&self) -> f32 { self.ty as f32 + self.size as f32 / 2.0 }
}

pub struct Unit {
    pub id: u32, pub kind: U, pub team: u8, pub x: f32, pub y: f32, pub ang: f32,
    pub hp: f32, pub ammo: f32, pub fuel: f32, pub lights: bool,
    pub order: Order, pub bore: bool,
    pub path: Vec<(i32, i32)>, pub pi: usize, pub goal: (f32, f32), pub has_goal: bool,
    pub repath: f32, pub path_goal: (i32, i32),
    pub cd: f32, pub think: f32, pub tgt_u: u32, pub tgt_b: u32, pub tgt_l: u32,
    pub dig_t: (i32, i32), pub dig_p: f32, pub dead: bool,
}

pub struct Line {
    pub id: u32, pub team: u8, pub tier: u8,
    pub pts: Vec<(f32, f32)>, pub seg: Vec<f32>, pub total: f32,
    pub items: Vec<(Item, f32)>, pub srcs: Vec<u32>, pub dst: u32, pub hp: f32,
}

#[derive(Clone, Copy)]
pub struct Edge { pub len: f32, pub cap: f32, pub kind: u8, pub load: f32, pub lk: f32 }

#[derive(Clone, Copy, Default, Debug)]
pub struct Pwr { pub gen: f32, pub dem: f32, pub eff: f32, pub loss: f32, pub comps: u32, pub siph: f32 }

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats { pub kills: u32, pub losses: u32, pub razed: u32, pub cut: u32, pub made: u32, pub waves: u32 }

#[derive(Default)]
pub struct Ai { pub stage: usize, pub t: f32, pub wave_t: f32, pub mole_t: f32, pub tunnel: bool, pub breach_t: f32 }

#[derive(Clone)]
pub struct Schematic { pub name: String, pub items: Vec<(B, i32, i32, u8)>, pub links: Vec<(usize, usize)>, pub w: i32, pub h: i32, pub cost: Vec<(Item, u32)> }

pub struct Sim {
    pub map: Map,
    pub rng: Rng,
    pub time: f32,
    pub tick_n: u64,
    pub over: u8,
    pub diff: u8,
    pub buildings: BTreeMap<u32, Building>,
    pub units: BTreeMap<u32, Unit>,
    pub lines: BTreeMap<u32, Line>,
    next_id: u32,
    pub graph: UnGraph<u32, Edge>,
    pub edge_hot: BTreeMap<(u32, u32), f32>,
    burned: Vec<(u32, u32, f32)>,
    power_dirty: bool,
    comp_of: BTreeMap<u32, usize>,
    comps: Vec<(f32, f32, bool, u8)>,
    loss_of: BTreeMap<u32, f32>,
    pub pwr: [Pwr; 3],
    siphoned: [f32; 3],
    pub tech: [u8; 3],
    pub etech: [u8; 3],
    pub research: Option<usize>,
    pub events: Vec<Vec<f32>>,
    pub toasts: Vec<String>,
    pub stats: Stats,
    pub ai: Ai,
    flashes: Vec<(f32, f32, f32, f32)>,
    pub schematics: Vec<Schematic>,
    ore_seen: BTreeSet<(i32, i32)>,
    nest_done: BTreeSet<(i32, i32)>,
    lava: Vec<(i32, i32)>,
    pub out: Vec<u8>,
    pub bin: Vec<u8>,
}

const DT: f32 = 1.0 / 60.0;

/// Детерминированный ГПСЧ (xorshift64) — без внешних зависимостей и без JS-импортов в WASM.
#[derive(Clone, Copy)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng((seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)) | 1) }
    pub fn next(&mut self) -> u32 { let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; (x >> 32) as u32 }
    pub fn f(&mut self) -> f32 { (self.next() >> 8) as f32 / 16777216.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    pub fn chance(&mut self, p: f32) -> bool { self.f() < p }
}

impl Sim {
    pub fn new(seed: u32, diff: u8) -> Sim {
        let map = Map::new(seed);
        let lava = (0..map.ore.len()).filter(|&i| map.ore[i] == ORE_LAVA).map(|i| ((i as i32) % MAP_W, (i as i32) / MAP_W)).collect();
        let mut s = Sim {
            map, rng: Rng::new(seed as u64 + 7), time: 0.0, tick_n: 0, over: 0, diff,
            buildings: BTreeMap::new(), units: BTreeMap::new(), lines: BTreeMap::new(), next_id: 1,
            graph: UnGraph::with_capacity(0, 0), edge_hot: BTreeMap::new(), burned: Vec::new(), power_dirty: true,
            comp_of: BTreeMap::new(), comps: Vec::new(), loss_of: BTreeMap::new(),
            pwr: [Pwr::default(); 3], siphoned: [0.0; 3],
            tech: [1; 3], etech: [1; 3], research: None, events: Vec::new(), toasts: Vec::new(),
            stats: Stats::default(), ai: Ai::default(), flashes: Vec::new(), schematics: Vec::new(),
            ore_seen: BTreeSet::new(), nest_done: BTreeSet::new(), lava, out: Vec::new(), bin: Vec::new(),
        };
        let pc = s.place(TEAM_PLAYER, B::Core, 15, MAP_H - 18, 0, true).unwrap();
        let ec = s.place(TEAM_ENEMY, B::Core, MAP_W - 18, 15, 0, true).unwrap();
        for id in [pc, ec] {
            if let Some(b) = s.buildings.get_mut(&id) {
                b.inb[Item::IronIngot as usize] = 160;
                b.inb[Item::Ammo as usize] = 40;
                b.inb[Item::Fuel as usize] = 24;
                b.inb[Item::Coal as usize] = 12;
            }
        }
        for team in [TEAM_PLAYER, TEAM_ENEMY] {
            let n = if team == TEAM_PLAYER { 4 } else { 3 };
            for _ in 0..n {
                let (x, y) = s.free_spot(team, 2.5);
                let id = s.spawn(U::Droid, team, x, y);
                if let Some(u) = s.units.get_mut(&id) { u.order = Order::Dig; }
            }
        }
        let nests = s.map.nests.clone();
        for (nx, ny) in nests { s.add_building(B::Nest, TEAM_NEUTRAL, nx - 1, ny - 1, 0); }
        s.map.reveal(16, MAP_H - 17, 11);
        s.light_pass();
        s.recompute_power();
        s.toasts.push("Вы в замкнутой пещере. Вокруг — порода и тьма.".into());
        s
    }

    fn tech_of(&self, team: u8) -> [u8; 3] { if team == TEAM_ENEMY { self.etech } else { self.tech } }
    pub fn core_id(&self, team: u8) -> u32 { self.buildings.values().find(|b| b.kind == B::Core && b.team == team).map(|b| b.id).unwrap_or(0) }
    pub fn core_pos(&self, team: u8) -> (f32, f32) {
        let id = self.core_id(team);
        self.buildings.get(&id).map(|b| (b.cx(), b.cy())).unwrap_or((16.0, 111.0))
    }

    // ═══ ТИК ═══════════════════════════════════════════════════════════════════
    pub fn tick(&mut self) {
        if self.over != 0 { return; }
        self.tick_n += 1;
        self.time += DT;
        self.flashes.retain_mut(|f| { f.3 -= DT; f.3 > 0.0 });
        if self.tick_n % 6 == 0 { self.slow_tick(DT * 6.0); }
        self.units_tick(DT);
        self.lines_tick(DT);
        if self.tick_n % 8 == 0 { self.light_pass(); }
    }

    fn slow_tick(&mut self, dt: f32) {
        if !self.burned.is_empty() {
            for b in self.burned.iter_mut() { b.2 -= dt; }
            let before = self.burned.len();
            self.burned.retain(|b| b.2 > 0.0);
            if self.burned.len() != before { self.power_dirty = true; }
        }
        if self.power_dirty || self.tick_n % 240 == 0 { self.recompute_power(); } else if self.tick_n % 30 == 0 { self.refresh_power(); }
        let ids: Vec<u32> = self.buildings.keys().copied().collect();
        for id in ids {
            if let Some(mut b) = self.buildings.remove(&id) {
                if !b.dead { self.step_building(&mut b, dt); }
                if b.dead { let by = if b.team == TEAM_PLAYER { TEAM_ENEMY } else if b.team == TEAM_ENEMY { TEAM_PLAYER } else { TEAM_NEUTRAL }; self.remove_building(id, true, by); } else { self.buildings.insert(id, b); }
            }
        }
        self.resupply();
        self.ai.t += dt; self.ai.wave_t += dt; self.ai.mole_t += dt; self.ai.breach_t -= dt;
        if self.ai.t >= 1.5 { self.ai.t = 0.0; self.ai_step(); }
    }

    // ═══ ЗДАНИЯ ════════════════════════════════════════════════════════════════
    fn add_building(&mut self, kind: B, team: u8, tx: i32, ty: i32, dir: u8) -> u32 {
        let d = bdef(kind);
        let id = self.next_id; self.next_id += 1;
        let mut b = Building {
            id, kind, team, tx, ty, size: d.size, dir, hp: d.hp, eff: 1.0, online: true,
            inb: [0; ITEM_COUNT], outb: [0; ITEM_COUNT], prog: 0.0, recipe: -1, fuel: 0.0,
            ammo: if kind == B::Turret || kind == B::Flamer { 10.0 } else { 0.0 },
            cd: 0.0, aim: 0.0, queue: Vec::new(), want: Vec::new(), siphon_from: 0, age: 0.0, dead: false,
        };
        if kind == B::CoalGen { b.fuel = 1.0; }
        if kind == B::Siphon { b.eff = 0.0; }
        for y in 0..d.size { for x in 0..d.size { self.map.occ[idx(tx + x, ty + y)] = id; } }
        self.events.push(vec![3.0, b.cx(), b.cy()]);
        self.buildings.insert(id, b);
        self.power_dirty = true;
        id
    }

    pub fn place(&mut self, team: u8, kind: B, tx: i32, ty: i32, dir: u8, free: bool) -> Result<u32, String> {
        let d = bdef(kind);
        if !inside(tx, ty) || !inside(tx + d.size - 1, ty + d.size - 1) { return Err("Вне карты".into()); }
        if !tech_ok(&self.tech_of(team), d.tech) { return Err("Требует исследования".into()); }
        let (mut ore, mut lava, mut seen) = (0u8, false, false);
        for y in 0..d.size { for x in 0..d.size {
            let i = idx(tx + x, ty + y);
            if self.map.rock[i] != FLOOR { return Err("Сначала пробурите породу".into()); }
            if self.map.occ[i] != 0 { return Err("Место занято".into()); }
            let o = self.map.ore[i];
            if o == ORE_LAVA { lava = true; if kind != B::Geothermal { return Err("Лава".into()); } }
            if (ORE_IRON..=ORE_TITAN).contains(&o) { ore = o; }
            if self.map.explored[i] == 1 { seen = true; }
        } }
        if kind == B::Drill && ore == 0 { return Err("Нужна жила руды".into()); }
        if kind == B::Geothermal && !lava { return Err("Нужна лава".into()); }
        if team == TEAM_PLAYER && !seen && !free { return Err("Тьма: сначала разведайте".into()); }
        if !free && !self.pay(team, d.cost) { return Err("Не хватает ресурсов".into()); }
        Ok(self.add_building(kind, team, tx, ty, dir))
    }

    fn pay(&mut self, team: u8, cost: &[(Item, u32)]) -> bool {
        let id = self.core_id(team);
        let Some(b) = self.buildings.get(&id) else { return false };
        if !cost.iter().all(|(it, n)| b.inb[*it as usize] >= *n) { return false; }
        if let Some(b) = self.buildings.get_mut(&id) { for (it, n) in cost { b.inb[*it as usize] -= *n; } }
        true
    }

    /// Снос: возврат половины стоимости в Ядро (правило Mindustry), содержимое здания теряется.
    pub fn demolish(&mut self, team: u8, id: u32) -> Result<(), String> {
        let Some(b) = self.buildings.get(&id) else { return Err("Нет здания".into()) };
        if b.team != team { return Err("Чужое".into()); }
        if b.kind == B::Core { return Err("Ядро сносить нельзя".into()); }
        let cost = bdef(b.kind).cost;
        if let Some(c) = self.buildings.get_mut(&self.core_id(team)) { for (it, n) in cost { c.inb[*it as usize] += n / 2; } }
        self.remove_building(id, false, team);
        Ok(())
    }

    fn remove_building(&mut self, id: u32, violent: bool, by: u8) {
        let Some(b) = self.buildings.remove(&id) else { return };
        for y in 0..b.size { for x in 0..b.size {
            let i = idx(b.tx + x, b.ty + y);
            if self.map.occ[i] == id { self.map.occ[i] = 0; }
        } }
        self.power_dirty = true;
        if violent {
            self.events.push(vec![1.0, b.cx(), b.cy(), b.size as f32 * 0.6]);
            self.flashes.push((b.cx(), b.cy(), 5.0, 0.5));
            if b.team == TEAM_ENEMY && by == TEAM_PLAYER { self.stats.razed += 1; }
            if b.team == TEAM_PLAYER && by == TEAM_ENEMY && b.kind != B::Lamp && b.kind != B::Pylon1 && b.kind != B::Bulkhead {
                self.toasts.push(format!("Потеряно: {}", bdef(b.kind).name));
            }
        }
        if b.kind == B::Fusion { self.cave_in(b.cx(), b.cy()); }
        if b.kind == B::Core { self.over = if b.team == TEAM_PLAYER { 2 } else { 1 }; }
        let dead_lines: Vec<u32> = self.lines.values().filter(|l| l.dst == id).map(|l| l.id).collect();
        for lid in dead_lines { self.remove_line(lid, false); }
        for l in self.lines.values_mut() { l.srcs.retain(|s| *s != id); }
        let orphans: Vec<u32> = self.lines.values().filter(|l| l.srcs.is_empty()).map(|l| l.id).collect();
        for lid in orphans { self.remove_line(lid, false); }
        if b.kind == B::Siphon && b.team == TEAM_PLAYER { self.toasts.push("Узел-вампир уничтожен — утечка прекращена".into()); }
    }

    fn targetable(&self, blind: bool, t: &Unit, d2: f32) -> bool {
        if blind { return true; }
        let lit = self.map.light_at(t.x, t.y) > DARK;
        if t.kind == U::Mole && !lit && d2 > 4.0 { return false; }
        lit
    }

    // ═══ СВЕТ И ТЬМА ══════════════════════════════════════════════════════════
    pub fn light_pass(&mut self) {
        self.map.light.fill(0.0);
        self.map.seen.fill(0);
        let mut own: Vec<(f32, f32)> = self.buildings.values().filter(|b| b.team == TEAM_PLAYER).map(|b| (b.cx(), b.cy())).collect();
        own.extend(self.units.values().filter(|u| u.team == TEAM_PLAYER).map(|u| (u.x, u.y)));
        let near = |x: f32, y: f32| own.iter().any(|p| (p.0 - x).powi(2) + (p.1 - y).powi(2) < 81.0);
        for b in self.buildings.values() {
            let r = bdef(b.kind).light;
            if r <= 0.0 { continue; }
            let on = match b.kind { B::Core | B::Geothermal | B::Fusion => true, _ => b.eff > 0.3 };
            if !on { continue; }
            let (cx, cy) = (b.cx(), b.cy());
            let cone = if b.kind == B::Floodlight { Some((b.dir as f32 * std::f32::consts::FRAC_PI_4, 0.45)) } else { None };
            let mark = b.team != TEAM_ENEMY || near(cx, cy);
            let inten = match b.kind { B::Core => 0.95, B::Smelter | B::Armory | B::Assembly | B::Chassis | B::Electronics => 0.8, B::Turret | B::Flamer => 0.7, B::CoalGen => 0.75, _ => 1.0 };
            self.map.cast(cx, cy, r, inten, cone, mark);
        }
        for &(lx, ly) in self.lava.iter() { self.map.cast(lx as f32 + 0.5, ly as f32 + 0.5, 4.0, 0.85, None, true); }
        for u in self.units.values() {
            if u.lights {
                let mark = u.team != TEAM_ENEMY || near(u.x, u.y);
                self.map.cast(u.x, u.y, 5.5, 0.95, Some((u.ang, 0.6)), mark);
            } else if u.team == TEAM_PLAYER {
                let (ux, uy) = (u.x.floor() as i32, u.y.floor() as i32);
                for y in (uy - 2)..=(uy + 2) { for x in (ux - 2)..=(ux + 2) {
                    if inside(x, y) { let i = idx(x, y); if (x - ux).abs() <= 1 && (y - uy).abs() <= 1 && self.map.light[i] < 0.35 { self.map.light[i] = 0.35; } self.map.seen[i] = 1; self.map.explored[i] = 1; }
                } }
            }
        }
        for f in self.flashes.clone().iter() { self.map.cast(f.0, f.1, f.2, (f.3 * 2.5).min(1.0), None, true); }
    }

    // ═══ СЧЁТ ════════════════════════════════════════════════════════════════════════
    pub fn score(&self) -> i64 {
        let m = match self.diff { 0 => 0.7, 2 => 1.6, _ => 1.0 };
        let base = self.stats.kills as i64 * 100 + self.stats.razed as i64 * 200 + self.stats.cut as i64 * 150
            + self.stats.made as i64 * 2 + self.stats.waves as i64 * 300
            + (self.tech[0] as i64 + self.tech[1] as i64 + self.tech[2] as i64 - 3) * 250 - self.stats.losses as i64 * 60;
        let bonus = if self.over == 1 { 3000 + (2400.0 - self.time).max(0.0) as i64 } else { (self.time * 0.5) as i64 };
        (((base + bonus).max(0) as f64) * m) as i64
    }
    /// w*h*5 байт: порода, руда, разведано, свет (0..255), видно сейчас.
    pub fn map_bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.map.rock.len() * 5);
        v.extend_from_slice(&self.map.rock);
        v.extend_from_slice(&self.map.ore);
        v.extend_from_slice(&self.map.explored);
        v.extend(self.map.light.iter().map(|l| (l.clamp(0.0, 1.0) * 255.0) as u8));
        v.extend_from_slice(&self.map.seen);
        v
    }
    pub fn phase(&self) -> usize { if self.time < 480.0 { 0 } else if self.time < 1080.0 { 1 } else if self.time < 1680.0 { 2 } else { 3 } }
}
