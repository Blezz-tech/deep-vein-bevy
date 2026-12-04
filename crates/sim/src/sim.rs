//! Deep Vein Logistics — детерминированная симуляция (60 тиков/с).
//! Никакого рендера: Bevy-оболочка и WASM-мост дёргают tick(), команды и снимок состояния.
use crate::defs::*;
use crate::map::{idx, inside, smooth, Map};
use petgraph::graph::{NodeIndex, UnGraph};
use petgraph::visit::EdgeRef;
use std::collections::{BTreeMap, BTreeSet};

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

    fn cave_in(&mut self, cx: f32, cy: f32) {
        for y in (cy as i32 - 4)..=(cy as i32 + 4) { for x in (cx as i32 - 4)..=(cx as i32 + 4) {
            if !inside(x, y) { continue; }
            let i = idx(x, y);
            if ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() > 3.6 { continue; }
            if self.map.rock[i] == FLOOR && self.map.occ[i] == 0 && self.map.ore[i] != ORE_LAVA && self.rng.chance(0.65) {
                self.map.rock[i] = SHALE; self.map.ore[i] = 0; self.map.dig[i] = 0;
            }
        } }
        self.explode(cx, cy, 4.0, 300.0, TEAM_NEUTRAL);
        self.power_dirty = true;
        self.toasts.push("Обрушение свода! Реактор взорвался".into());
    }

    fn hurt_building(&mut self, id: u32, dmg: f32, by: u8) {
        let dead = match self.buildings.get_mut(&id) { Some(b) if !b.dead => { b.hp -= dmg; b.hp <= 0.0 } _ => false };
        if dead { self.remove_building(id, true, by); }
    }

    fn explode(&mut self, x: f32, y: f32, r: f32, dmg: f32, by: u8) {
        self.events.push(vec![1.0, x, y, r]);
        self.flashes.push((x, y, r * 1.6, 0.35));
        let ids: Vec<u32> = self.units.values().filter(|u| !u.dead && (u.x - x).powi(2) + (u.y - y).powi(2) < r * r).map(|u| u.id).collect();
        for id in ids { self.hurt_unit(id, dmg, by); }
        let ids: Vec<u32> = self.buildings.values().filter(|b| !b.dead && (b.cx() - x).powi(2) + (b.cy() - y).powi(2) < (r + b.size as f32 * 0.5).powi(2)).map(|b| b.id).collect();
        for id in ids { self.hurt_building(id, dmg, by); }
        let ids: Vec<u32> = self.lines.values().filter(|l| l.pts.iter().any(|p| (p.0 - x).powi(2) + (p.1 - y).powi(2) < r * r)).map(|l| l.id).collect();
        for id in ids { self.hurt_line(id, dmg, by); }
    }

    fn step_building(&mut self, b: &mut Building, dt: f32) {
        let d = bdef(b.kind);
        let eff = b.eff;
        let tech = self.tech_of(b.team);
        b.age += dt;
        match b.kind {
            B::Drill => {
                let o = self.map.ore[idx(b.tx, b.ty)];
                if (ORE_IRON..=ORE_TITAN).contains(&o) && eff > 0.3 {
                    b.prog += dt * eff / 1.6;
                    if b.prog >= 1.0 { b.prog = 0.0; let it = ore_item(o) as usize; if b.outb[it] < 8 { b.outb[it] += 1; if b.team == TEAM_PLAYER { self.stats.made += 1; } } }
                }
            }
            B::CoalGen => {
                if b.fuel <= 0.0 && b.inb[Item::Coal as usize] > 0 { b.inb[Item::Coal as usize] -= 1; b.fuel = 1.0; }
                b.online = b.fuel > 0.0;
                if b.online { b.fuel -= dt / 5.0; }
            }
            B::Geothermal | B::Fusion => { b.online = true; }
            B::Charger | B::Lamp | B::Floodlight | B::Substation => { b.online = eff > 0.3; }
            B::Smelter | B::Electronics | B::Chassis | B::Armory => {
                let rs = recipes(b.kind);
                if b.recipe >= 0 {
                    let r = &rs[b.recipe as usize];
                    b.prog += dt * eff.max(0.15) / r.time;
                    if b.prog >= 1.0 {
                        if r.out.iter().all(|(it, n)| b.outb[*it as usize] + *n <= 12) {
                            for (it, n) in r.inp { b.inb[*it as usize] -= *n; }
                            for (it, n) in r.out { b.outb[*it as usize] += *n; if b.team == TEAM_PLAYER { self.stats.made += *n; } }
                            b.recipe = -1; b.prog = 0.0;
                        } else { b.prog = 1.0; }
                    }
                }
                if b.recipe < 0 && eff > 0.15 {
                    for (k, r) in rs.iter().enumerate() {
                        if tech_ok(&tech, r.tech) && r.inp.iter().all(|(it, n)| b.inb[*it as usize] >= *n) {
                            b.recipe = k as i32; b.prog = 0.0; break;
                        }
                    }
                }
            }
            B::Assembly | B::Core => {
                if !b.queue.is_empty() && eff > 0.15 {
                    let u = b.queue[0];
                    b.prog += dt * eff.max(0.2) / udef(u).build;
                    if b.prog >= 1.0 {
                        b.prog = 0.0; b.queue.remove(0);
                        let (x, y) = self.free_spot_at(b.cx(), b.cy(), b.size as f32 * 0.5 + 0.8);
                        let id = self.spawn(u, b.team, x, y);
                        if let Some(un) = self.units.get_mut(&id) {
                            if b.team == TEAM_PLAYER { un.order = Order::Move(b.cx() + 2.5, b.cy() + 3.0); self.toasts.push(format!("{} готов", udef(u).name)); }
                        }
                    }
                } else if b.queue.is_empty() { b.prog = 0.0; }
            }
            B::Research => {
                if eff < 0.3 { return; }
                let Some(br) = self.research else { return };
                let lvl = self.tech[br];
                if lvl >= 4 { return; }
                let req = tech_req(br, lvl);
                b.prog += dt;
                if b.prog < 0.5 { return; }
                b.prog = 0.0;
                for (k, (it, n)) in req.iter().enumerate() {
                    let have = b.want.get(k).map(|w| w.1).unwrap_or(0);
                    if have < *n && b.inb[*it as usize] > 0 {
                        b.inb[*it as usize] -= 1;
                        if k < b.want.len() { b.want[k].1 += 1; } else { b.want.push((*it, 1)); }
                        break;
                    }
                }
                if req.iter().enumerate().all(|(k, (_, n))| b.want.get(k).map(|w| w.1).unwrap_or(0) >= *n) {
                    self.tech[br] += 1; b.want.clear();
                    self.toasts.push(format!("Исследовано: {} (ур. {})", TECH_NAMES[br][lvl as usize], lvl + 1));
                    self.events.push(vec![3.0, b.cx(), b.cy()]);
                }
            }
            B::Turret | B::Flamer => {
                // перезарядка: патроны из входного буфера (их привозят линии)
                let max = if b.kind == B::Flamer { 40.0 } else { 30.0 };
                if b.ammo < max && b.inb[Item::Ammo as usize] > 0 {
                    b.inb[Item::Ammo as usize] -= 1;
                    b.ammo = (b.ammo + 5.0).min(max);
                }
                self.turret_step(b, dt);
            }
            _ => {}
        }
        let _ = d;
    }

    fn wants(&self, b: &Building) -> Vec<Item> {
        let mut v: Vec<Item> = Vec::new();
        match b.kind {
            B::Turret | B::Flamer => v.push(Item::Ammo),
            B::CoalGen => v.push(Item::Coal),
            B::Research => {
                if let Some(br) = self.research {
                    if b.team == TEAM_PLAYER {
                        let req = tech_req(br, self.tech[br]);
                        for (k, (it, n)) in req.iter().enumerate() {
                            if b.want.get(k).map(|w| w.1).unwrap_or(0) < *n { v.push(*it); }
                        }
                    }
                }
            }
            B::Assembly => { for u in [U::Buggy, U::Tank, U::Walker, U::Mole] { for (it, _) in udef(u).cost { if !v.contains(it) { v.push(*it); } } } }
            B::Core => { for (it, _) in udef(U::Droid).cost { v.push(*it); } }
            _ => { let tech = self.tech_of(b.team); for r in recipes(b.kind) { if tech_ok(&tech, r.tech) { for (it, _) in r.inp { if !v.contains(it) { v.push(*it); } } } } }
        }
        v
    }
    #[allow(dead_code)]
    fn accepts(&self, b: &Building, it: Item) -> bool {
        match b.kind { B::Core | B::Storage => true, _ => self.wants(b).contains(&it) }
    }

    fn turret_step(&mut self, b: &mut Building, dt: f32) {
        b.cd -= dt;
        if b.eff < 0.3 || b.ammo < 1.0 { return; }
        let flamer = b.kind == B::Flamer;
        let range = if flamer { 3.4 } else { 6.2 };
        let (cx, cy) = (b.cx(), b.cy());
        let mut best = 0u32; let mut bd = range * range;
        for u in self.units.values() {
            if u.dead || u.team == b.team { continue; }
            let d2 = (u.x - cx).powi(2) + (u.y - cy).powi(2);
            if d2 < bd && self.targetable(false, u, d2) { bd = d2; best = u.id; }
        }
        if best == 0 {
            for o in self.buildings.values() {
                if o.dead || o.team == b.team { continue; }
                let d2 = (o.cx() - cx).powi(2) + (o.cy() - cy).powi(2);
                if d2 < bd && self.map.light_at(o.cx(), o.cy()) > DARK { bd = d2; best = o.id; }
            }
        }
        if best == 0 { return; }
        let (tx, ty) = if let Some(u) = self.units.get(&best) { (u.x, u.y) } else if let Some(o) = self.buildings.get(&best) { (o.cx(), o.cy()) } else { return };
        b.aim = (ty - cy).atan2(tx - cx);
        if b.cd > 0.0 { return; }
        let bonus = if b.team == TEAM_PLAYER && self.tech[2] >= 4 { 1.25 } else { 1.0 };
        if flamer {
            b.ammo -= 2.0; b.cd = 0.4;
            let ids: Vec<u32> = self.units.values().filter(|u| !u.dead && u.team != b.team && {
                let dx = u.x - cx; let dy = u.y - cy; let d = (dx * dx + dy * dy).sqrt();
                d < range && ((dy.atan2(dx) - b.aim + std::f32::consts::PI * 3.0) % (std::f32::consts::TAU) - std::f32::consts::PI).abs() < 0.6
            }).map(|u| u.id).collect();
            self.events.push(vec![0.0, cx, cy, tx, ty, 1.0]);
            for id in ids { self.hurt_unit(id, 20.0 * bonus, b.team); }
        } else {
            b.ammo -= 1.0; b.cd = 0.42;
            self.events.push(vec![0.0, cx, cy, tx, ty, 0.0]);
            if let Some(u) = self.units.get(&best) { let (x, y) = (u.x, u.y); let _ = (x, y); self.hurt_unit(best, 17.0 * bonus, b.team); }
            else { self.hurt_building(best, 17.0 * bonus * 0.6, b.team); }
        }
    }

    fn targetable(&self, blind: bool, t: &Unit, d2: f32) -> bool {
        if blind { return true; }
        let lit = self.map.light_at(t.x, t.y) > DARK;
        if t.kind == U::Mole && !lit && d2 > 4.0 { return false; }
        lit
    }

    // ═══ ЭНЕРГОСЕТЬ (petgraph) ═════════════════════════════════════════════════
    fn recompute_power(&mut self) {
        self.power_dirty = false;
        let mut g: UnGraph<u32, Edge> = UnGraph::with_capacity(self.buildings.len(), self.buildings.len() * 2);
        let mut node: BTreeMap<u32, NodeIndex> = BTreeMap::new();
        let mut pyl: Vec<(u32, f32, f32, f32, f32, f32, f32)> = Vec::new();
        for b in self.buildings.values() {
            let d = bdef(b.kind);
            if d.power != 0.0 || d.pylon.is_some() {
                node.insert(b.id, g.add_node(b.id));
                if let Some((span, cap)) = d.pylon { pyl.push((b.id, b.cx(), b.cy(), span, cap, if b.kind == B::Pylon2 { 0.5 } else { 1.0 }, b.size as f32)); }
            }
        }
        for i in 0..pyl.len() { for j in (i + 1)..pyl.len() {
            let (a, b) = (pyl[i], pyl[j]);
            let dist = (a.1 - b.1).hypot(a.2 - b.2);
            if dist <= a.3.min(b.3) && !self.burned.iter().any(|x| (x.0 == a.0 && x.1 == b.0) || (x.0 == b.0 && x.1 == a.0)) && self.map.los(a.1, a.2, b.1, b.2, false) {
                g.add_edge(node[&a.0], node[&b.0], Edge { len: dist, cap: a.4.min(b.4), kind: 0, load: 0.0, lk: a.5.max(b.5) });
            }
        } }
        for b in self.buildings.values() {
            let d = bdef(b.kind);
            if d.pylon.is_some() { continue; }
            let mut best: Option<(u32, f32)> = None;
            if b.kind == B::Siphon {
                if let Some(p) = self.buildings.get(&b.siphon_from) {
                    if bdef(p.kind).pylon.is_some() && (p.cx() - b.cx()).hypot(p.cy() - b.cy()) <= 3.6 { best = Some((p.id, (p.cx() - b.cx()).hypot(p.cy() - b.cy()))); }
                }
            } else {
                let r0 = WIRE_RADIUS + (b.size as f32 - 1.0) * 0.5;
                for p in pyl.iter() {
                    let r = r0 + (p.6 - 1.0) * 0.5;
                    let dist = (p.1 - b.cx()).hypot(p.2 - b.cy());
                    if dist <= r && best.map(|x| dist < x.1).unwrap_or(true) { best = Some((p.0, dist)); }
                }
            }
            if let Some((pid, dist)) = best {
                if let (Some(&a), Some(&c)) = (node.get(&b.id), node.get(&pid)) {
                    g.add_edge(a, c, Edge { len: dist, cap: f32::INFINITY, kind: 1, load: 0.0, lk: 1.0 });
                }
            }
        }
        // компоненты связности
        let mut comp: BTreeMap<u32, usize> = BTreeMap::new();
        let mut comps: Vec<(f32, f32, bool, u8)> = Vec::new(); // gen, dem, substation, team
        for &n in node.values() {
            if comp.contains_key(&g[n]) { continue; }
            let ci = comps.len();
            let (mut gen, mut dem, mut sub, mut team) = (0.0f32, 0.0f32, false, 0u8);
            let mut stack = vec![n];
            while let Some(c) = stack.pop() {
                if comp.contains_key(&g[c]) { continue; }
                comp.insert(g[c], ci);
                if let Some(b) = self.buildings.get(&g[c]) {
                    if b.kind != B::Siphon { team = b.team; }
                    let d = bdef(b.kind);
                    if b.kind == B::Substation { sub = true; }
                    if d.power > 0.0 && (b.kind != B::CoalGen || b.online) { gen += d.power; }
                    if d.power < 0.0 { dem += -d.power; }
                }
                for nb in g.neighbors(c) { if !comp.contains_key(&g[nb]) { stack.push(nb); } }
            }
            comps.push((gen, dem, sub, team));
        }
        // вампиры: считаем украденное, отдаём бонус чужой команде
        let mut lost = [0.0f32; 3];
        let mut gain = [0.0f32; 3];
        for b in self.buildings.values() {
            if b.kind != B::Siphon { continue; }
            if let Some(&ci) = node.get(&b.id).and_then(|n| comp.get(&g[*n])) {
                let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { comps[ci].0 / comps[ci].1 };
                let st = SIPHON_KW * eff;
                lost[comps[ci].3 as usize] += st;
                gain[b.team as usize] += st;
            }
        }
        self.siphoned = lost;
        for c in comps.iter_mut() { if c.3 != TEAM_NEUTRAL { c.0 += gain[c.3 as usize]; } }
        // потоки: от каждого потребителя к ближайшему генератору (закон Кирхгофа в игре)
        let ids: Vec<u32> = node.keys().copied().collect();
        let mut effs: BTreeMap<u32, f32> = BTreeMap::new();
        let mut loss_of: BTreeMap<u32, f32> = BTreeMap::new();
        let mut loads: Vec<f32> = vec![0.0; g.edge_count()];
        for &cid in ids.iter() {
            let Some(b) = self.buildings.get(&cid) else { continue };
            let d = bdef(b.kind);
            if d.power >= 0.0 { effs.insert(cid, 1.0); continue; }
            let Some(&cn) = node.get(&cid) else { continue };
            let ci = comp[&g[cn]];
            let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { (comps[ci].0 / comps[ci].1).max(0.0) };
            // Дейкстра до ближайшего генератора
            let mut dist: BTreeMap<NodeIndex, f32> = BTreeMap::new();
            let mut prev: BTreeMap<NodeIndex, (NodeIndex, usize)> = BTreeMap::new();
            let mut done: BTreeSet<NodeIndex> = BTreeSet::new();
            dist.insert(cn, 0.0);
            let mut gen_node: Option<NodeIndex> = None;
            loop {
                let cur = dist.iter().filter(|(k, _)| !done.contains(k)).min_by(|a, b| a.1.partial_cmp(b.1).unwrap()).map(|(k, v)| (*k, *v));
                let Some((c, cd)) = cur else { break };
                done.insert(c);
                if c != cn {
                    if let Some(bb) = self.buildings.get(&g[c]) {
                        let dd = bdef(bb.kind);
                        if dd.power > 0.0 && (bb.kind != B::CoalGen || bb.online) { gen_node = Some(c); break; }
                    }
                }
                for e in g.edges(c) {
                    let nb = e.target();
                    if done.contains(&nb) { continue; }
                    let nd = cd + e.weight().len;
                    if dist.get(&nb).map(|v| nd < *v).unwrap_or(true) { dist.insert(nb, nd); prev.insert(nb, (c, e.id().index())); }
                }
            }
            let mut loss = 0.0;
            if let Some(mut cur) = gen_node {
                while let Some((p, ei)) = prev.get(&cur).copied() {
                    let w = g.edge_weight(petgraph::graph::EdgeIndex::new(ei)).copied().unwrap();
                    loads[ei] += -d.power * eff;
                    if w.kind == 0 && !comps[ci].2 { loss += w.len * 0.002 * w.lk; }
                    cur = p;
                }
            }
            loss_of.insert(cid, loss.min(0.6));
            effs.insert(cid, (eff * (1.0 - loss.min(0.6))).clamp(0.0, 1.0));
        }
        for (ei, e) in g.edge_weights_mut().enumerate() { e.load = loads[ei]; }
        // перегрузка и перегорание
        let mut hot: BTreeMap<(u32, u32), f32> = BTreeMap::new();
        let mut burn: Vec<(u32, u32)> = Vec::new();
        for e in g.edge_references() {
            if e.weight().kind != 0 { continue; }
            let (a, b) = (g[e.source()], g[e.target()]);
            let key = if a < b { (a, b) } else { (b, a) };
            let mut h = self.edge_hot.get(&key).copied().unwrap_or(0.0);
            if e.weight().load > e.weight().cap { h += 1.0; } else { h = (h - 0.5).max(0.0); }
            if h >= 6.0 { burn.push(key); h = 0.0; }
            hot.insert(key, h);
        }
        self.edge_hot = hot;
        for k in burn {
            self.burned.push((k.0, k.1, 30.0));
            self.toasts.push("Кабель перегорел от перегрузки! Проложите дублирующую магистраль".into());
            if let (Some(a), Some(b)) = (self.buildings.get(&k.0), self.buildings.get(&k.1)) {
                let (x, y) = ((a.cx() + b.cx()) / 2.0, (a.cy() + b.cy()) / 2.0);
                self.events.push(vec![1.0, x, y, 1.5]);
            }
            self.power_dirty = true;
        }
        for b in self.buildings.values_mut() { b.eff = effs.get(&b.id).copied().unwrap_or(1.0); }
        self.comp_of = comp; self.comps = comps; self.loss_of = loss_of;
        self.graph = g;
        self.summarize();
    }

    /// Быстрое обновление баланса (без пересчёта графа): генераторы могли встать/заработать.
    fn refresh_power(&mut self) {
        let mut comps = self.comps.clone();
        for c in comps.iter_mut() { c.0 = 0.0; c.1 = 0.0; }
        for b in self.buildings.values() {
            if let Some(&ci) = self.comp_of.get(&b.id) {
                let d = bdef(b.kind);
                if d.power > 0.0 && (b.kind != B::CoalGen || b.online) { comps[ci].0 += d.power; }
                if d.power < 0.0 { comps[ci].1 += -d.power; }
            }
        }
        for b in self.buildings.values_mut() {
            if let Some(&ci) = self.comp_of.get(&b.id) {
                let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { (comps[ci].0 / comps[ci].1).max(0.0) };
                let l = self.loss_of.get(&b.id).copied().unwrap_or(0.0);
                b.eff = (eff * (1.0 - l)).clamp(0.0, 1.0);
            }
        }
        self.comps = comps;
        self.summarize();
    }

    fn summarize(&mut self) {
        let mut p: [Pwr; 3] = [Pwr::default(); 3];
        for c in self.comps.iter() {
            let t = c.3 as usize;
            if t > 1 { continue; }
            p[t].gen += c.0; p[t].dem += c.1; p[t].comps += 1;
            p[t].eff = if p[t].dem <= p[t].gen { 1.0 } else { p[t].gen / p[t].dem.max(1.0) };
        }
        p[0].siph = self.siphoned[0]; p[1].siph = self.siphoned[1];
        self.pwr = p;
    }

    // ═══ СВОБОДНЫЕ КОНВЕЙЕРЫ (сплайны) ═════════════════════════════════════════
    pub fn line_cost(&self, total: f32, tier: u8) -> u32 { ((total * 0.35 + 4.0) * if tier == 2 { 1.8 } else { 1.0 }) as u32 }

    pub fn add_line(&mut self, team: u8, srcs: Vec<u32>, dst: u32, tier: u8, free: bool) -> Result<u32, String> {
        let Some(db) = self.buildings.get(&dst) else { return Err("Нет приёмника".into()) };
        if db.team != team { return Err("Чужое здание".into()); }
        if tier == 2 && self.tech_of(team)[1] < 2 { return Err("Tier 2: нужны магистрали".into()); }
        let mut routes: Vec<(u32, Vec<(f32, f32)>, f32)> = Vec::new();
        let mut cost = 0u32;
        for s in srcs.iter() {
            let Some(sb) = self.buildings.get(s) else { continue };
            if sb.team != team || s == &dst { continue; }
            let granite = self.tech_of(team)[0] >= 2;
            let path = self.map.astar(sb.tx + sb.size / 2, sb.ty + sb.size / 2, db.tx + db.size / 2, db.ty + db.size / 2, false, granite, db.size / 2 + 1)
                .ok_or_else(|| format!("Нет прохода от «{}» — пробурите туннель", bdef(sb.kind).name))?;
            let mut pts: Vec<(f32, f32)> = vec![(sb.cx(), sb.cy())];
            for p in path.iter().skip(1) { pts.push((p.0 as f32 + 0.5, p.1 as f32 + 0.5)); }
            pts.push((db.cx(), db.cy()));
            let sm = smooth(&self.map, &pts);
            let mut seg = Vec::new(); let mut total = 0.0;
            for k in 1..sm.len() { let l = (sm[k].0 - sm[k - 1].0).hypot(sm[k].1 - sm[k - 1].1); seg.push(l); total += l; }
            cost += self.line_cost(total, tier);
            routes.push((*s, sm, total));
            let _ = seg;
        }
        if routes.is_empty() { return Err("Нет источников".into()); }
        if !free && !self.pay(team, &[(Item::IronIngot, cost)]) { return Err(format!("Нужно {} слитков", cost)); }
        let mut first = 0;
        for (s, pts, total) in routes {
            let mut seg = Vec::new();
            for k in 1..pts.len() { seg.push((pts[k].0 - pts[k - 1].0).hypot(pts[k].1 - pts[k - 1].1)); }
            let id = self.next_id; self.next_id += 1;
            self.lines.insert(id, Line { id, team, tier, pts, seg, total, items: Vec::new(), srcs: vec![s], dst, hp: 150.0 });
            if first == 0 { first = id; }
        }
        Ok(first)
    }

    /// Снос своей линии. Груз в пути теряется (как содержимое блока в Mindustry).
    pub fn del_line(&mut self, team: u8, id: u32) -> Result<(), String> {
        let Some(l) = self.lines.get(&id) else { return Err("Нет линии".into()) };
        if l.team != team { return Err("Чужая линия".into()); }
        self.remove_line(id, false);
        Ok(())
    }

    fn remove_line(&mut self, id: u32, violent: bool) {
        if let Some(l) = self.lines.remove(&id) {
            if violent {
                let p = l.pts[l.pts.len() / 2];
                self.events.push(vec![1.0, p.0, p.1, 1.0]);
                if l.team == TEAM_ENEMY { self.stats.cut += 1; }
                else { self.toasts.push("Конвейерная линия перерезана!".into()); }
            }
        }
    }
    fn hurt_line(&mut self, id: u32, dmg: f32, by: u8) {
        let dead = match self.lines.get_mut(&id) { Some(l) => { l.hp -= dmg; l.hp <= 0.0 } None => false };
        if dead { self.remove_line(id, true); }
        let _ = by;
    }

    fn lines_tick(&mut self, dt: f32) {
        let ids: Vec<u32> = self.lines.keys().copied().collect();
        for id in ids {
            let Some(mut l) = self.lines.remove(&id) else { continue };
            let sp = LINE_SPEED[(l.tier - 1) as usize];
            // Что готов принять получатель: грузим только нужное, иначе конец линии встанет.
            let wants: Option<Vec<Item>> = self.buildings.get(&l.dst).map(|b| if matches!(b.kind, B::Core | B::Storage) { ITEMS.to_vec() } else { self.wants(b) });
            for s in l.srcs.clone().iter() {
                let Some(b) = self.buildings.get_mut(s) else { continue };
                if b.dead { continue; }
                let hub = matches!(b.kind, B::Core | B::Storage);
                let mut loaded = false;
                for it in 0..ITEM_COUNT {
                    if b.outb[it] == 0 { continue; }
                    if !wants.as_ref().map(|w| w.contains(&ITEMS[it])).unwrap_or(true) { continue; }
                    if l.items.iter().all(|x| x.1 > 0.6) { b.outb[it] -= 1; l.items.push((ITEMS[it], 0.0)); loaded = true; }
                    break;
                }
                // Хабы раздают дальше свой склад — так Ядро снабжает цеха и турели.
                if hub && !loaded {
                    for it in 0..ITEM_COUNT {
                        if b.inb[it] == 0 { continue; }
                        if !wants.as_ref().map(|w| w.contains(&ITEMS[it])).unwrap_or(true) { continue; }
                        if l.items.iter().all(|x| x.1 > 0.6) { b.inb[it] -= 1; l.items.push((ITEMS[it], 0.0)); }
                        break;
                    }
                }
            }
            for it in l.items.iter_mut() { it.1 += sp * dt; }
            l.items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            for k in 1..l.items.len() { let lim = l.items[k - 1].1 - 0.5; if l.items[k].1 > lim { l.items[k].1 = lim; } }
            let mut keep = Vec::with_capacity(l.items.len());
            let total = l.total;
            for (it, off) in l.items.drain(..) {
                if off >= total {
                    let ok = match self.buildings.get_mut(&l.dst) {
                        Some(b) if !b.dead => {
                            let cap = if matches!(b.kind, B::Core | B::Storage) { 4000 } else { 16 };
                            if wants.as_ref().map(|w| w.contains(&it)).unwrap_or(true) && b.inb[it as usize] < cap { b.inb[it as usize] += 1; true } else { false }
                        }
                        _ => true,
                    };
                    if !ok { keep.push((it, total)); }
                } else { keep.push((it, off)); }
            }
            l.items = keep;
            self.lines.insert(id, l);
        }
    }

    pub fn line_pos(l: &Line, off: f32) -> (f32, f32, f32) {
        let mut d = off.max(0.0);
        for k in 0..l.seg.len() {
            if d <= l.seg[k] || k == l.seg.len() - 1 {
                let t = if l.seg[k] > 0.0 { (d / l.seg[k]).min(1.0) } else { 0.0 };
                let (a, b) = (l.pts[k], l.pts[k + 1]);
                return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, (b.1 - a.1).atan2(b.0 - a.0));
            }
            d -= l.seg[k];
        }
        (l.pts[0].0, l.pts[0].1, 0.0)
    }

    // ═══ ЮНИТЫ ═════════════════════════════════════════════════════════════════
    pub fn spawn(&mut self, kind: U, team: u8, x: f32, y: f32) -> u32 {
        let d = udef(kind);
        let id = self.next_id; self.next_id += 1;
        let hp = d.hp * if team == TEAM_PLAYER && self.tech[0] >= 3 { 1.3 } else { 1.0 };
        self.units.insert(id, Unit {
            id, kind, team, x, y, ang: 0.0, hp, ammo: d.ammo, fuel: d.fuel, lights: d.lights,
            order: Order::None, bore: false, path: Vec::new(), pi: 0, goal: (x, y), has_goal: false,
            repath: 0.0, path_goal: (-1, -1), cd: 0.0, think: self.rng.range(0.0, 0.3),
            tgt_u: 0, tgt_b: 0, tgt_l: 0, dig_t: (0, 0), dig_p: 0.0, dead: false,
        });
        id
    }

    fn free_spot_at(&self, cx: f32, cy: f32, r0: f32) -> (f32, f32) {
        for r in 0..8 {
            for a in 0..10 {
                let ang = a as f32 / 10.0 * std::f32::consts::TAU + r as f32 * 0.7;
                let rad = r0 + r as f32 * 0.8;
                let (x, y) = (cx + ang.cos() * rad, cy + ang.sin() * rad);
                if self.map.walkable(x.floor() as i32, y.floor() as i32) { return (x.floor() + 0.5, y.floor() + 0.5); }
            }
        }
        (cx, cy)
    }
    fn free_spot(&self, team: u8, r: f32) -> (f32, f32) { let (x, y) = self.core_pos(team); self.free_spot_at(x, y, r) }

    fn hurt_unit(&mut self, id: u32, dmg: f32, by: u8) {
        let dead = match self.units.get_mut(&id) { Some(u) if !u.dead => { u.hp -= dmg; u.hp <= 0.0 } _ => false };
        if dead {
            if let Some(u) = self.units.remove(&id) {
                self.events.push(vec![1.0, u.x, u.y, 0.8]);
                self.flashes.push((u.x, u.y, 3.0, 0.25));
                if u.team == TEAM_ENEMY && by == TEAM_PLAYER { self.stats.kills += 1; }
                if u.team == TEAM_PLAYER && by == TEAM_ENEMY { self.stats.losses += 1; }
                if u.team == TEAM_NEUTRAL && by == TEAM_PLAYER { self.stats.kills += 1; }
            }
        }
    }

    fn units_tick(&mut self, dt: f32) {
        let ids: Vec<u32> = self.units.keys().copied().collect();
        for id in ids {
            if let Some(mut u) = self.units.remove(&id) {
                if !u.dead { self.step_unit(&mut u, dt); }
                if !u.dead { self.units.insert(id, u); }
            }
        }
        // расталкивание
        let pts: Vec<(u32, f32, f32)> = self.units.values().map(|u| (u.id, u.x, u.y)).collect();
        if pts.len() > 1 && pts.len() < 400 {
            let mut push: BTreeMap<u32, (f32, f32)> = BTreeMap::new();
            for i in 0..pts.len() { for j in (i + 1)..pts.len() {
                let dx = pts[i].1 - pts[j].1; let dy = pts[i].2 - pts[j].2;
                let d2 = dx * dx + dy * dy;
                if d2 < 0.49 && d2 > 0.0001 {
                    let d = d2.sqrt(); let f = (0.7 - d) * 0.5 / d;
                    let e = push.entry(pts[i].0).or_insert((0.0, 0.0)); e.0 += dx * f; e.1 += dy * f;
                    let e = push.entry(pts[j].0).or_insert((0.0, 0.0)); e.0 -= dx * f; e.1 -= dy * f;
                }
            } }
            for (id, (px, py)) in push {
                if let Some(u) = self.units.get_mut(&id) {
                    let nx = u.x + px.clamp(-0.15, 0.15); let ny = u.y + py.clamp(-0.15, 0.15);
                    if self.map.walkable(nx.floor() as i32, ny.floor() as i32) { u.x = nx; u.y = ny; }
                }
            }
        }
    }

    fn step_unit(&mut self, u: &mut Unit, dt: f32) {
        let d = udef(u.kind);
        u.cd -= dt; u.think -= dt;
        if u.think <= 0.0 { u.think = 0.25 + self.rng.range(0.0, 0.12); self.think_unit(u); }
        // цели
        let (mut tx, mut ty, mut has, mut rng) = (0.0f32, 0.0f32, false, d.range);
        if u.tgt_u != 0 {
            match self.units.get(&u.tgt_u) { Some(t) if !t.dead && t.team != u.team => { tx = t.x; ty = t.y; has = true; } _ => u.tgt_u = 0 }
        }
        if !has && u.tgt_b != 0 {
            match self.buildings.get(&u.tgt_b) { Some(b) if !b.dead => { tx = b.cx(); ty = b.cy(); has = true; rng = d.range + b.size as f32 * 0.55; } _ => u.tgt_b = 0 }
        }
        if !has && u.tgt_l != 0 {
            match self.lines.get(&u.tgt_l) { Some(l) => { let p = l.pts[l.pts.len() / 2]; tx = p.0; ty = p.1; has = true; } _ => u.tgt_l = 0 }
        }
        // бурение по метке (дроиды) или по пути (буровые танки, кроты)
        if u.dig_t != (0, 0) {
            let (dx, dy) = u.dig_t;
            let (ux, uy) = (u.x.floor() as i32, u.y.floor() as i32);
            if (ux - dx).abs() <= 1 && (uy - dy).abs() <= 1 {
                let rock = self.map.rock[idx(dx, dy)];
                let mut time = match rock { SHALE => d.dig.max(0.5), GRANITE => d.dig.max(0.5) * 4.0, FLOOR => { u.dig_t = (0, 0); u.dig_p = 0.0; 0.0 }, _ => 0.0 };
                if rock == GRANITE && self.tech_of(u.team)[0] < 2 { time = 0.0; if u.team == TEAM_PLAYER && self.rng.chance(0.02) { self.toasts.push("Гранит: нужны алмазные коронки (Горное дело, ур. 2)".into()); } u.dig_t = (0, 0); u.dig_p = 0.0; }
                if time > 0.0 {
                    u.dig_p += dt / time;
                    if self.rng.chance(0.15) { self.events.push(vec![2.0, dx as f32, dy as f32]); }
                    if u.dig_p >= 1.0 {
                        self.open_tile(dx, dy, u.team);
                        u.dig_t = (0, 0); u.dig_p = 0.0;
                    }
                }
                return;
            }
        }
        let dist = if has { (tx - u.x).hypot(ty - u.y) } else { 99.0 };
        // движение
        if has && dist > rng * 0.85 { u.goal = (tx, ty); u.has_goal = true; }
        else if !has {
            match u.order {
                Order::None => { u.has_goal = false; }
                Order::Dig => {}
                Order::Move(x, y) | Order::Attack(x, y) => {
                    if (x - u.x).hypot(y - u.y) > 0.8 { u.goal = (x, y); u.has_goal = true; } else { u.order = Order::None; u.has_goal = false; }
                }
                Order::Siphon(pid) => {
                    if let Some(b) = self.buildings.get(&pid) { u.goal = (b.cx(), b.cy()); u.has_goal = true; } else { u.order = Order::None; }
                }
                Order::Mine(lid) => {
                    if let Some(l) = self.lines.get(&lid) { let p = l.pts[l.pts.len() / 2]; u.goal = (p.0, p.1); u.has_goal = true; } else { u.order = Order::None; }
                }
            }
        } else { u.has_goal = false; }
        self.move_unit(u, dt);
        // спец-приказы
        if let Order::Siphon(pid) = u.order {
            if let Some(b) = self.buildings.get(&pid) {
                if (b.cx() - u.x).hypot(b.cy() - u.y) <= b.size as f32 * 0.5 + 1.7 {
                    let (sx, sy) = (u.x.floor() as i32, u.y.floor() as i32);
                    let ok = self.map.occ[idx(sx, sy)] == 0 && self.map.ore[idx(sx, sy)] != ORE_LAVA;
                    if ok {
                        let id = self.add_building(B::Siphon, u.team, sx, sy, 0);
                        if let Some(s) = self.buildings.get_mut(&id) { s.siphon_from = pid; }
                        if u.team == TEAM_PLAYER { self.toasts.push("Узел-вампир установлен: высасываем энергию врага".into()); }
                        u.order = Order::None;
                    }
                }
            }
        }
        if let Order::Mine(lid) = u.order {
            if let Some(l) = self.lines.get(&lid) {
                let p = l.pts[l.pts.len() / 2];
                if (p.0 - u.x).hypot(p.1 - u.y) < 1.3 {
                    self.hurt_line(lid, 9999.0, u.team);
                    self.explode(u.x, u.y, 1.8, 90.0, u.team);
                    self.hurt_unit(u.id, 35.0, u.team);
                    u.order = Order::None;
                    return;
                }
            }
        }
        // стрельба
        if has && dist <= rng && u.cd <= 0.0 && u.ammo >= 1.0 && d.dmg > 0.0 {
            u.cd = d.cd; u.ammo -= 1.0;
            u.ang = (ty - u.y).atan2(tx - u.x);
            let bonus = if u.team == TEAM_PLAYER && self.tech[2] >= 4 { 1.25 } else { 1.0 };
            self.events.push(vec![0.0, u.x, u.y, tx, ty, 0.0]);
            if u.tgt_u != 0 { self.hurt_unit(u.tgt_u, d.dmg * bonus, u.team); }
            else if u.tgt_b != 0 { self.hurt_building(u.tgt_b, d.dmg * bonus * d.vs_b, u.team); }
            else { self.hurt_line(u.tgt_l, d.dmg * bonus * d.vs_b, u.team); }
        }
    }

    fn move_unit(&mut self, u: &mut Unit, dt: f32) {
        if !u.has_goal { return; }
        let d = udef(u.kind);
        let (gx, gy) = u.goal;
        let (gtx, gty) = (gx.floor() as i32, gy.floor() as i32);
        let (utx, uty) = (u.x.floor() as i32, u.y.floor() as i32);
        let far = (gx - u.x).hypot(gy - u.y);
        if far < 0.2 { u.has_goal = false; u.path.clear(); return; }
        u.repath -= dt;
        if u.path.is_empty() || u.pi >= u.path.len() || u.repath <= 0.0 || u.path_goal != (gtx, gty) {
            let granite = self.tech_of(u.team)[0] >= 2;
            let mut p = self.map.astar(utx, uty, gtx, gty, false, granite, 0);
            if p.is_none() && u.bore && d.dig > 0.0 { p = self.map.astar(utx, uty, gtx, gty, true, granite, 0); }
            u.repath = 2.6; u.path_goal = (gtx, gty);
            match p {
                Some(p) => { u.pi = if p.len() > 1 { 1 } else { 0 }; u.path = p; }
                None => {
                    u.path.clear(); u.has_goal = false;
                    if u.order != Order::Dig { u.order = Order::None; }
                    if u.team == TEAM_PLAYER { self.toasts.push(format!("{}: нет прохода — пробурите туннель", d.name)); }
                    return;
                }
            }
        }
        let (px, py) = if u.pi < u.path.len() { (u.path[u.pi].0 as f32 + 0.5, u.path[u.pi].1 as f32 + 0.5) } else { (gx, gy) };
        if u.pi < u.path.len() {
            let (nx, ny) = u.path[u.pi];
            if !inside(nx, ny) { u.repath = 0.0; return; }
            let i = idx(nx, ny);
            if self.map.rock[i] != FLOOR {
                if (utx - nx).abs() <= 1 && (uty - ny).abs() <= 1 && d.dig > 0.0 { u.dig_t = (nx, ny); u.dig_p = 0.0; }
                else { u.repath = 0.0; }
                return;
            }
            if self.map.occ[i] != 0 && (nx, ny) != (gtx, gty) { u.repath = 0.0; return; }
        }
        let dx = px - u.x; let dy = py - u.y; let dd = (dx * dx + dy * dy).sqrt();
        if dd < 0.12 { u.pi += 1; return; }
        let lit = self.map.light_at(u.x, u.y) > DARK;
        let mut sp = d.speed;
        if !lit && u.kind != U::Mole && u.kind != U::Crawler { sp *= 0.5; }
        if d.fuel > 0.0 && u.fuel <= 0.0 { sp *= 0.4; }
        let step = (sp * dt).min(dd);
        let nx = u.x + dx / dd * step; let ny = u.y + dy / dd * step;
        let mut moved = false;
        if self.map.walkable(nx.floor() as i32, ny.floor() as i32) || (nx.floor() as i32, ny.floor() as i32) == (gtx, gty) && self.map.open(gtx, gty) { u.x = nx; u.y = ny; moved = true; }
        else if self.map.walkable(nx.floor() as i32, u.y.floor() as i32) { u.x = nx; moved = true; }
        else if self.map.walkable(u.x.floor() as i32, ny.floor() as i32) { u.y = ny; moved = true; }
        if !moved { u.repath = 0.0; return; }
        u.ang = dy.atan2(dx);
        if d.burn > 0.0 { u.fuel = (u.fuel - d.burn * step).max(0.0); }
    }

    fn think_unit(&mut self, u: &mut Unit) {
        if u.kind == U::Droid { self.think_droid(u); return; }
        let d = udef(u.kind);
        let blind = u.kind == U::Crawler;
        // проверка текущих целей
        if u.tgt_u != 0 { let ok = self.units.get(&u.tgt_u).map(|t| !t.dead && t.team != u.team && (t.x - u.x).powi(2) + (t.y - u.y).powi(2) < (d.vision + 2.0).powi(2)).unwrap_or(false); if !ok { u.tgt_u = 0; } }
        if u.tgt_u == 0 && u.tgt_b != 0 { let ok = self.buildings.get(&u.tgt_b).map(|b| !b.dead && (b.cx() - u.x).powi(2) + (b.cy() - u.y).powi(2) < (d.vision + 3.0).powi(2)).unwrap_or(false); if !ok { u.tgt_b = 0; } }
        if u.tgt_u != 0 { return; }
        let vis2 = d.vision * d.vision;
        let mut best = 0u32; let mut bd = vis2;
        for t in self.units.values() {
            if t.dead || t.team == u.team { continue; }
            let d2 = (t.x - u.x).powi(2) + (t.y - u.y).powi(2);
            if d2 < bd && self.targetable(blind, t, d2) { bd = d2; best = t.id; }
        }
        if best != 0 { u.tgt_u = best; u.tgt_b = 0; u.tgt_l = 0; return; }
        if u.tgt_b != 0 { return; }
        let mut bb = 0u32; let mut bd2 = vis2;
        for b in self.buildings.values() {
            if b.dead || b.team == u.team { continue; }
            let d2 = (b.cx() - u.x).powi(2) + (b.cy() - u.y).powi(2);
            if d2 < bd2 && (blind || self.map.light_at(b.cx(), b.cy()) > DARK) { bd2 = d2; bb = b.id; }
        }
        if bb != 0 { u.tgt_b = bb; u.tgt_l = 0; return; }
        if u.kind == U::Mole && u.tgt_l == 0 {
            let mut bl = 0u32; let mut bd3 = vis2;
            for l in self.lines.values() {
                if l.team == u.team { continue; }
                let p = l.pts[l.pts.len() / 2];
                let d2 = (p.0 - u.x).powi(2) + (p.1 - u.y).powi(2);
                if d2 < bd3 { bd3 = d2; bl = l.id; }
            }
            u.tgt_l = bl;
        }
    }

    fn think_droid(&mut self, u: &mut Unit) {
        let mark = if u.team == TEAM_ENEMY { 2 } else { 1 };
        let granite = self.tech_of(u.team)[0] >= 2;
        let (ux, uy) = (u.x.floor() as i32, u.y.floor() as i32);
        if u.dig_t != (0, 0) {
            let i = idx(u.dig_t.0, u.dig_t.1);
            if self.map.dig[i] != mark || self.map.rock[i] == FLOOR || self.map.rock[i] == OBSIDIAN { u.dig_t = (0, 0); u.dig_p = 0.0; }
        }
        if u.dig_t == (0, 0) {
            let mut best: Option<((i32, i32), (i32, i32), f32)> = None;
            for y in 1..(MAP_H - 1) { for x in 1..(MAP_W - 1) {
                let i = idx(x, y);
                if self.map.dig[i] != mark || self.map.rock[i] == FLOOR || self.map.rock[i] == OBSIDIAN { continue; }
                if self.map.rock[i] == GRANITE && !granite { continue; }
                let mut stand: Option<(i32, i32)> = None;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if self.map.walkable(x + dx, y + dy) { stand = Some((x + dx, y + dy)); break; }
                }
                let Some(st) = stand else { continue };
                let d2 = ((x - ux) * (x - ux) + (y - uy) * (y - uy)) as f32;
                if best.map(|b| d2 < b.2).unwrap_or(true) { best = Some(((x, y), st, d2)); }
            } }
            if let Some((t, st, _)) = best { u.dig_t = t; u.dig_p = 0.0; u.goal = (st.0 as f32 + 0.5, st.1 as f32 + 0.5); u.has_goal = true; u.repath = 0.0; }
            else if !u.has_goal {
                let (cx, cy) = self.core_pos(u.team);
                if (cx - u.x).hypot(cy - u.y) > 4.0 { u.goal = (cx + (u.id % 5) as f32 - 2.0, cy + ((u.id / 5) % 5) as f32 - 2.0); u.has_goal = true; }
            }
        } else {
            let (tx, ty) = u.dig_t;
            if (ux - tx).abs() > 1 || (uy - ty).abs() > 1 {
                let mut stand: Option<(i32, i32)> = None;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if self.map.walkable(tx + dx, ty + dy) { stand = Some((tx + dx, ty + dy)); break; }
                }
                if let Some(st) = stand { u.goal = (st.0 as f32 + 0.5, st.1 as f32 + 0.5); u.has_goal = true; } else { u.dig_t = (0, 0); }
            } else { u.has_goal = false; }
        }
    }

    pub fn open_tile(&mut self, tx: i32, ty: i32, team: u8) {
        if !inside(tx, ty) { return; }
        let i = idx(tx, ty);
        if self.map.rock[i] == FLOOR || self.map.rock[i] == OBSIDIAN { return; }
        self.map.rock[i] = FLOOR; self.map.dig[i] = 0;
        self.power_dirty = true;
        self.map.reveal(tx, ty, 2);
        self.events.push(vec![5.0, tx as f32, ty as f32]);
        let o = self.map.ore[i];
        if team == TEAM_PLAYER && (ORE_IRON..=ORE_TITAN).contains(&o) && !self.ore_seen.contains(&(tx, ty)) {
            self.ore_seen.insert((tx, ty));
            self.toasts.push(format!("Обнаружено: {}", ORE_NAMES[o as usize]));
        }
        let nests = self.map.nests.clone();
        for (nx, ny) in nests {
            if (tx - nx).abs() <= 3 && (ty - ny).abs() <= 3 && !self.nest_done.contains(&(nx, ny)) {
                self.nest_done.insert((nx, ny));
                for k in 0..3 { let id = self.spawn(U::Crawler, TEAM_NEUTRAL, nx as f32 + k as f32 * 0.5 - 0.5, ny as f32 + 0.5); if let Some(u) = self.units.get_mut(&id) { u.order = Order::Attack(tx as f32 + 0.5, ty as f32 + 0.5); } }
                if team == TEAM_PLAYER { self.toasts.push("Гнездо! Слепые твари вырвались наружу".into()); }
            }
        }
        if team == TEAM_ENEMY && self.ai.breach_t <= 0.0 {
            let near = self.buildings.values().any(|b| b.team == TEAM_PLAYER && (b.cx() - tx as f32).abs() < 9.0 && (b.cy() - ty as f32).abs() < 9.0);
            if near { self.ai.breach_t = 40.0; self.toasts.push("Прорыв! Враг прокопал туннель рядом с вашей базой".into()); }
        }
    }

    fn resupply(&mut self) {
        let hubs: Vec<(u8, f32, f32, B, u32)> = self.buildings.values()
            .filter(|b| matches!(b.kind, B::Core | B::Storage | B::Charger | B::Armory))
            .map(|b| (b.team, b.cx(), b.cy(), b.kind, b.id)).collect();
        let ids: Vec<u32> = self.units.keys().copied().collect();
        for id in ids {
            let Some(u) = self.units.get_mut(&id) else { continue };
            let d = udef(u.kind);
            if d.fuel <= 0.0 && d.ammo <= 0.0 { continue; }
            for h in hubs.iter() {
                if h.0 != u.team || (h.1 - u.x).powi(2) + (h.2 - u.y).powi(2) > 30.0 { continue; }
                if let Some(hb) = self.buildings.get_mut(&h.4) {
                    if u.ammo < d.ammo && hb.inb[Item::Ammo as usize] > 0 { let n = (d.ammo - u.ammo).min(4.0) as u32; hb.inb[Item::Ammo as usize] -= n.min(hb.inb[Item::Ammo as usize]); u.ammo += n as f32; }
                    if u.fuel < d.fuel {
                        if d.battery && (h.3 == B::Charger || h.3 == B::Core) { u.fuel = (u.fuel + 12.0).min(d.fuel); }
                        else if !d.battery && hb.inb[Item::Fuel as usize] > 0 { hb.inb[Item::Fuel as usize] -= 1; u.fuel = (u.fuel + 10.0).min(d.fuel); }
                    }
                }
                break;
            }
        }
    }

    // ═══ СВЕТ И ТЬМА ═══════════════════════════════════════════════════════════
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

    // ═══ ПРОИЗВОДСТВО ЮНИТОВ ═══════════════════════════════════════════════════
    pub fn produce(&mut self, team: u8, bid: u32, unit: U) -> Result<(), String> {
        let Some(b) = self.buildings.get(&bid) else { return Err("Нет здания".into()) };
        if b.team != team { return Err("Чужое".into()); }
        if b.kind != B::Assembly && !(b.kind == B::Core && unit == U::Droid) { return Err("Здесь нельзя".into()); }
        if b.queue.len() >= 5 { return Err("Очередь заполнена".into()); }
        if !tech_ok(&self.tech_of(team), udef(unit).tech) { return Err("Требует исследования".into()); }
        let cost = udef(unit).cost;
        let droid_n = self.units.values().filter(|u| u.team == team && u.kind == U::Droid).count();
        if unit == U::Droid && droid_n + b.queue.iter().filter(|q| **q == U::Droid).count() >= 10 { return Err("Максимум 10 дроидов".into()); }
        let Some(b) = self.buildings.get_mut(&bid) else { return Err("Нет здания".into()) };
        if !cost.iter().all(|(it, n)| b.inb[*it as usize] >= *n) { return Err("Не хватает деталей на складе".into()); }
        for (it, n) in cost { b.inb[*it as usize] -= *n; }
        b.queue.push(unit);
        Ok(())
    }

    pub fn set_research(&mut self, branch: usize) {
        if self.research != Some(branch) {
            self.research = Some(branch);
            for b in self.buildings.values_mut() { if b.kind == B::Research { b.want.clear(); } }
        }
    }

    // ═══ ИИ ВРАГА ══════════════════════════════════════════════════════════════
    fn force_place(&mut self, kind: B, tx: i32, ty: i32) -> Option<u32> {
        let d = bdef(kind);
        for y in 0..d.size { for x in 0..d.size {
            if !inside(tx + x, ty + y) { return None; }
            let i = idx(tx + x, ty + y);
            if self.map.rock[i] != FLOOR { self.map.rock[i] = FLOOR; self.map.dig[i] = 0; }
            if self.map.occ[i] != 0 || self.map.ore[i] == ORE_LAVA { return None; }
        } }
        Some(self.add_building(kind, TEAM_ENEMY, tx, ty, 0))
    }

    /// ИИ ставит бур на первую свободную жилу (уголь — в первую очередь) и сразу тянет линии.
    fn ai_add_drill(&mut self) -> bool {
        let (ecx, ecy) = (MAP_W - 17, 16);
        let mut spots: Vec<(i32, i32, u8)> = Vec::new();
        for y in (ecy - 6)..=(ecy + 6) { for x in (ecx - 10)..=(ecx + 8) {
            let i = idx(x, y);
            if self.map.rock[i] == FLOOR && self.map.occ[i] == 0 && (ORE_IRON..=ORE_TITAN).contains(&self.map.ore[i]) {
                spots.push((x, y, self.map.ore[i]));
            }
        } }
        // уголь первым делом: без него встанут генератор и сталеварение
        spots.sort_by_key(|s| if s.2 == ORE_COAL { 0 } else { 1 });
        let Some((x, y, o)) = spots.into_iter().next() else { return false };
        let Some(id) = self.force_place(B::Drill, x, y) else { return false };
        let sm = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Smelter).map(|b| b.id);
        if let Some(s) = sm { let _ = self.add_line(TEAM_ENEMY, vec![id], s, 1, true); }
        if o == ORE_COAL {
            let ec = self.core_id(TEAM_ENEMY);
            let cg = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::CoalGen).map(|b| b.id);
            if let Some(c) = cg { let _ = self.add_line(TEAM_ENEMY, vec![id], c, 1, true); }
            let _ = self.add_line(TEAM_ENEMY, vec![id], ec, 1, true);
        }
        true
    }

    fn ai_step(&mut self) {
        let (ecx, ecy) = (MAP_W - 17, 16);
        let t = self.time;
        // расписание технологий
        let sched: [(f32, usize, u8); 7] = [(300.0, 0, 2), (420.0, 1, 2), (480.0, 2, 2), (720.0, 0, 3), (900.0, 2, 3), (1080.0, 1, 3), (1320.0, 2, 4)];
        for (tm, b, l) in sched { if t >= tm && self.etech[b] < l { self.etech[b] = l; } }
        let mut next = true;
        match self.ai.stage {
            0 => {
                for y in (ecy - 7)..=(ecy + 7) { for x in (ecx - 11)..=(ecx + 9) {
                    if inside(x, y) && self.map.rock[idx(x, y)] != FLOOR && self.map.rock[idx(x, y)] != OBSIDIAN { self.map.dig[idx(x, y)] = 2; }
                } }
            }
            1 => {
                let mut open = 0; let mut tot = 0;
                for y in (ecy - 7)..=(ecy + 7) { for x in (ecx - 11)..=(ecx + 9) {
                    if inside(x, y) { tot += 1; if self.map.rock[idx(x, y)] == FLOOR { open += 1; } }
                } }
                if open * 100 / tot < 75 { next = false; } else {
                    self.force_place(B::Smelter, ecx - 4, ecy - 1);
                    self.force_place(B::CoalGen, ecx - 4, ecy + 2);
                    self.force_place(B::Storage, ecx + 4, ecy + 1);
                }
            }
            2 => {
                for (x, y) in [(ecx - 5, ecy - 4), (ecx + 4, ecy - 4), (ecx - 6, ecy + 6)] { self.force_place(B::Pylon1, x, y); }
            }
            3 => {
                for (x, y) in [(ecx - 8, ecy), (ecx + 6, ecy + 3), (ecx - 1, ecy - 5), (ecx - 9, ecy - 5)] { self.force_place(B::Lamp, x, y); }
            }
            4 => {
                let arm = self.force_place(B::Armory, ecx + 5, ecy - 2);
                let t1 = self.force_place(B::Turret, ecx - 10, ecy - 3);
                let t2 = self.force_place(B::Turret, ecx - 10, ecy + 3);
                if let Some(a) = arm { for t in [t1, t2].into_iter().flatten() { let _ = self.add_line(TEAM_ENEMY, vec![a], t, 1, true); } }
            }
            5 => { self.force_place(B::Assembly, ecx - 3, ecy + 4); self.force_place(B::Chassis, ecx + 1, ecy + 4); }
            6..=10 => { if !self.ai_add_drill() { next = false; } }
            11 => {
                // физическая разводка: плавильня сдаёт в ядро, ядро раздаёт цехам, цеха питают сборку
                let ec = self.core_id(TEAM_ENEMY);
                let sm = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Smelter).map(|b| b.id);
                let ar = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Armory).map(|b| b.id);
                let ch = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Chassis).map(|b| b.id);
                let asm = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Assembly).map(|b| b.id);
                if let Some(s) = sm { let _ = self.add_line(TEAM_ENEMY, vec![s], ec, 1, true); }
                if let (Some(s), Some(c)) = (sm, ch) { let _ = self.add_line(TEAM_ENEMY, vec![s], c, 1, true); }
                if let Some(a) = ar { let _ = self.add_line(TEAM_ENEMY, vec![ec], a, 1, true); }
                if let (Some(a), Some(s)) = (ar, asm) { let _ = self.add_line(TEAM_ENEMY, vec![a], s, 1, true); }
                if let (Some(c), Some(s)) = (ch, asm) { let _ = self.add_line(TEAM_ENEMY, vec![c], s, 1, true); }
                if let Some(s) = asm { let _ = self.add_line(TEAM_ENEMY, vec![ec], s, 1, true); }
            }
            _ => {
                // проходка к игроку
                if !self.ai.tunnel && t > 170.0 {
                    self.ai.tunnel = true;
                    let (px, py) = self.core_pos(TEAM_PLAYER);
                    if let Some(path) = self.map.astar(ecx - 12, ecy, px as i32, py as i32, true, true, 6) {
                        for p in path { let i = idx(p.0, p.1); if self.map.rock[i] != FLOOR && self.map.rock[i] != OBSIDIAN { self.map.dig[i] = 2; } }
                    }
                }
                // расширение добычи
                if self.tick_n % 600 == 0 {
                    let drills = self.buildings.values().filter(|b| b.team == TEAM_ENEMY && b.kind == B::Drill).count();
                    if drills < 7 { let _ = self.ai_add_drill(); }
                }
                // дроиды
                let droids = self.units.values().filter(|u| u.team == TEAM_ENEMY && u.kind == U::Droid).count();
                if droids < 3 { let (x, y) = self.free_spot(TEAM_ENEMY, 2.5); let id = self.spawn(U::Droid, TEAM_ENEMY, x, y); if let Some(u) = self.units.get_mut(&id) { u.order = Order::Dig; } }
                // турели
                let turrets = self.buildings.values().filter(|b| b.team == TEAM_ENEMY && b.kind == B::Turret).count();
                if turrets < 5 && t > 420.0 {
                    for (x, y) in [(ecx - 10, ecy), (ecx - 7, ecy + 6), (ecx + 7, ecy - 5)] {
                        if self.buildings.values().any(|b| b.tx == x && b.ty == y) { continue; }
                        if let Some(tid) = self.force_place(B::Turret, x, y) {
                            if let Some(a) = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Armory).map(|b| b.id) { let _ = self.add_line(TEAM_ENEMY, vec![a], tid, 1, true); }
                            break;
                        }
                    }
                }
                // производство
                if let Some(a) = self.buildings.values().find(|b| b.team == TEAM_ENEMY && b.kind == B::Assembly).map(|b| b.id) {
                    let qlen = self.buildings.get(&a).map(|b| b.queue.len()).unwrap_or(0);
                    let army = self.units.values().filter(|u| u.team == TEAM_ENEMY && u.kind != U::Droid).count();
                    if qlen < 2 && army < 14 {
                        let want: Vec<U> = if self.etech[2] >= 4 && self.rng.chance(0.35) { vec![U::Walker] }
                            else if self.etech[2] >= 2 && self.rng.chance(0.65) { vec![U::Tank] } else { vec![U::Buggy] };
                        for u in want { if self.produce(TEAM_ENEMY, a, u).is_err() { let _ = self.produce(TEAM_ENEMY, a, U::Buggy); } }
                    }
                }
                // волны
                let ready: Vec<u32> = self.units.values().filter(|u| u.team == TEAM_ENEMY && u.kind != U::Droid && u.order == Order::None).map(|u| u.id).collect();
                let need = match self.diff { 0 => 5, 2 => 3, _ => 4 };
                if ready.len() >= need && self.ai.wave_t > match self.diff { 0 => 150.0, 2 => 75.0, _ => 105.0 } && t > match self.diff { 0 => 420.0, 2 => 240.0, _ => 300.0 } {
                    self.ai.wave_t = 0.0;
                    let (px, py) = self.core_pos(TEAM_PLAYER);
                    for id in ready {
                        if let Some(u) = self.units.get_mut(&id) {
                            u.order = Order::Attack(px + self.rng.range(-2.0, 2.0), py + self.rng.range(-2.0, 2.0));
                            u.bore = udef(u.kind).dig > 0.0;
                        }
                    }
                    self.stats.waves += 1;
                    self.toasts.push("Враг выслал ударную группу!".into());
                }
                // кроты-диверсанты
                if self.etech[2] >= 3 && self.ai.mole_t > 90.0 {
                    self.ai.mole_t = 0.0;
                    let target = self.buildings.values().filter(|b| b.team == TEAM_PLAYER && bdef(b.kind).pylon.is_some())
                        .min_by(|a, b| (a.cx() - ecx as f32).partial_cmp(&(b.cx() - ecx as f32)).unwrap()).map(|b| b.id);
                    if let Some(pid) = target {
                        let (x, y) = self.free_spot(TEAM_ENEMY, 3.0);
                        let id = self.spawn(U::Mole, TEAM_ENEMY, x, y);
                        if let Some(u) = self.units.get_mut(&id) { u.order = Order::Siphon(pid); u.bore = true; }
                    }
                }
            }
        }
        if next { self.ai.stage += 1; }
    }

    // ═══ СХЕМЫ (Blueprints) ═════════════════════════════════════════════════════
    pub fn save_schematic(&mut self, name: String, x0: i32, y0: i32, x1: i32, y1: i32) -> Result<usize, String> {
        let (ax, bx) = (x0.min(x1), x0.max(x1)); let (ay, by) = (y0.min(y1), y0.max(y1));
        let picks: Vec<Building> = self.buildings.values()
            .filter(|b| b.team == TEAM_PLAYER && b.kind != B::Core && b.tx >= ax && b.tx <= bx && b.ty >= ay && b.ty <= by).cloned().collect();
        if picks.is_empty() { return Err("В рамке нет построек".into()); }
        let (mx, my) = (picks.iter().map(|b| b.tx).min().unwrap(), picks.iter().map(|b| b.ty).min().unwrap());
        let items: Vec<(B, i32, i32, u8)> = picks.iter().map(|b| (b.kind, b.tx - mx, b.ty - my, b.dir)).collect();
        let idx_of: BTreeMap<u32, usize> = picks.iter().enumerate().map(|(k, b)| (b.id, k)).collect();
        let mut links = Vec::new();
        for l in self.lines.values() {
            if l.team != TEAM_PLAYER { continue; }
            if let (Some(&s), Some(&d)) = (l.srcs.first().and_then(|s| idx_of.get(s)), idx_of.get(&l.dst)) { links.push((s, d)); }
        }
        let w = items.iter().map(|i| i.1 + bdef(i.0).size).max().unwrap_or(1);
        let h = items.iter().map(|i| i.2 + bdef(i.0).size).max().unwrap_or(1);
        let mut cost: Vec<(Item, u32)> = Vec::new();
        for i in items.iter() { for (it, n) in bdef(i.0).cost { if let Some(c) = cost.iter_mut().find(|c| c.0 == *it) { c.1 += *n; } else { cost.push((*it, *n)); } } }
        self.schematics.push(Schematic { name, items, links, w, h, cost });
        Ok(self.schematics.len() - 1)
    }

    pub fn place_schematic(&mut self, si: usize, tx: i32, ty: i32) -> Result<u32, String> {
        let Some(s) = self.schematics.get(si).cloned() else { return Err("Нет схемы".into()) };
        if !self.pay(TEAM_PLAYER, &s.cost) { return Err("Не хватает ресурсов".into()); }
        let mut ids: Vec<Option<u32>> = Vec::new();
        let mut built = 0;
        for (kind, dx, dy, dir) in s.items.iter() {
            let mut res = None;
            for (ox, oy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                if let Ok(id) = self.place(TEAM_PLAYER, *kind, tx + dx + ox, ty + dy + oy, *dir, true) { res = Some(id); break; }
            }
            if res.is_some() { built += 1; }
            ids.push(res);
        }
        let tier = if self.tech[1] >= 2 { 2 } else { 1 };
        for (a, b) in s.links.iter() {
            if let (Some(Some(sa)), Some(Some(db))) = (ids.get(*a), ids.get(*b)) { let _ = self.add_line(TEAM_PLAYER, vec![*sa], *db, tier, true); }
        }
        if built == 0 { return Err("Нет места: пробурите зал".into()); }
        Ok(built as u32)
    }

    // ═══ СЧЁТ ══════════════════════════════════════════════════════════════════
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
