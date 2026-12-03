use bevy::prelude::*;
use noise::{NoiseFn, Perlin};
use petgraph::unionfind::UnionFind;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

pub const MW: i32 = 96;
pub const MH: i32 = 72;
pub const TILE: f32 = 48.0;
pub const RES_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResKind {
    Iron,
    Copper,
    Coal,
    Crystal,
    Titanium,
    Steel,
    Circuits,
    Ammo,
}
pub const ALL_RES: [ResKind; RES_COUNT] = [ResKind::Iron, ResKind::Copper, ResKind::Coal, ResKind::Crystal, ResKind::Titanium, ResKind::Steel, ResKind::Circuits, ResKind::Ammo];
impl ResKind {
    pub fn index(self) -> usize { self as usize }
    pub fn name(self) -> &'static str {
        match self {
            ResKind::Iron => "Железо", ResKind::Copper => "Медь", ResKind::Coal => "Уголь", ResKind::Crystal => "Кристаллы",
            ResKind::Titanium => "Титан", ResKind::Steel => "Сталь", ResKind::Circuits => "Микросхемы", ResKind::Ammo => "Боеприпасы",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            ResKind::Iron => "Fe", ResKind::Copper => "Cu", ResKind::Coal => "C", ResKind::Crystal => "Q",
            ResKind::Titanium => "Ti", ResKind::Steel => "St", ResKind::Circuits => "Si", ResKind::Ammo => "Ammo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ore { None, Iron, Copper, Coal, Crystal, Titanium }
impl Ore {
    pub fn res(self) -> Option<ResKind> {
        match self { Ore::Iron => Some(ResKind::Iron), Ore::Copper => Some(ResKind::Copper), Ore::Coal => Some(ResKind::Coal), Ore::Crystal => Some(ResKind::Crystal), Ore::Titanium => Some(ResKind::Titanium), Ore::None => None }
    }
    pub fn index(self) -> u8 { self as u8 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain { Rock, Floor, Lava }

#[derive(Clone)]
pub struct Tile { pub terrain: Terrain, pub ore: Ore, pub hard: u8, pub variant: u8, pub explored: bool }

#[derive(Clone)]
pub struct Stock(pub [f32; RES_COUNT]);
impl Default for Stock {
    fn default() -> Self { Self([90.0, 45.0, 25.0, 0.0, 0.0, 0.0, 0.0, 10.0]) }
}
impl Stock {
    pub fn get(&self, r: ResKind) -> f32 { self.0[r.index()] }
    pub fn add(&mut self, r: ResKind, n: f32) { self.0[r.index()] = (self.0[r.index()] + n).max(0.0); }
    pub fn can(&self, cost: &[(ResKind, f32)]) -> bool { cost.iter().all(|(r, n)| self.get(*r) >= *n) }
    pub fn spend(&mut self, cost: &[(ResKind, f32)]) { for (r, n) in cost { self.add(*r, -*n); } }
    pub fn refund(&mut self, cost: &[(ResKind, f32)], ratio: f32) { for (r, n) in cost { self.add(*r, (*n * ratio).floor()); } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tech { Mining2, Mining3, Mining4, Power2, Power3, Power4, War2, War3, War4 }
pub const ALL_TECHS: [Tech; 9] = [Tech::Mining2, Tech::Mining3, Tech::Mining4, Tech::Power2, Tech::Power3, Tech::Power4, Tech::War2, Tech::War3, Tech::War4];
impl Tech {
    pub fn index(self) -> usize { self as usize }
    pub fn name(self) -> &'static str {
        match self {
            Tech::Mining2 => "Алмазные коронки", Tech::Mining3 => "Кристаллическая металлургия", Tech::Mining4 => "Титановые сплавы",
            Tech::Power2 => "Высоковольтные магистрали", Tech::Power3 => "Геотермальный контур", Tech::Power4 => "Термоядерный синтез",
            Tech::War2 => "Бронетехника", Tech::War3 => "Диверсии и стелс", Tech::War4 => "Осадные машины",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Tech::Mining2 => "Бурение гранита, +25% к скорости дроидов.",
            Tech::Mining3 => "Оптико-электронный цех, +65% к скорости бурения.",
            Tech::Mining4 => "Автобуры работают на 35% быстрее.",
            Tech::Power2 => "Пролёт 22 тайла, сеть 800 кВт, конвейеры ×1.5.",
            Tech::Power3 => "Геотермальные станции, потери линии −85%.",
            Tech::Power4 => "Мощность генераторов +50%.",
            Tech::War2 => "Сборочный цех и боевой мех «Бастион».",
            Tech::War3 => "+15% скорость и +25% урон шагоходов.",
            Tech::War4 => "Шагоходы наносят +75% урона.",
        }
    }
    pub fn cost(self) -> &'static [(ResKind, f32)] {
        match self {
            Tech::Mining2 => &[(ResKind::Iron, 30.0), (ResKind::Coal, 20.0)],
            Tech::Mining3 => &[(ResKind::Steel, 20.0), (ResKind::Crystal, 8.0)],
            Tech::Mining4 => &[(ResKind::Circuits, 8.0), (ResKind::Titanium, 12.0)],
            Tech::Power2 => &[(ResKind::Copper, 30.0), (ResKind::Iron, 20.0)],
            Tech::Power3 => &[(ResKind::Steel, 25.0), (ResKind::Circuits, 6.0)],
            Tech::Power4 => &[(ResKind::Titanium, 18.0), (ResKind::Circuits, 12.0)],
            Tech::War2 => &[(ResKind::Steel, 20.0), (ResKind::Ammo, 8.0)],
            Tech::War3 => &[(ResKind::Circuits, 8.0), (ResKind::Titanium, 5.0)],
            Tech::War4 => &[(ResKind::Titanium, 20.0), (ResKind::Ammo, 18.0)],
        }
    }
    pub fn time(self) -> f32 { match self { Tech::Mining2 | Tech::Power2 | Tech::War2 => 28.0, Tech::Mining3 | Tech::Power3 | Tech::War3 => 42.0, _ => 56.0 } }
    pub fn requires(self) -> Option<Tech> {
        match self {
            Tech::Mining3 => Some(Tech::Mining2), Tech::Mining4 => Some(Tech::Mining3),
            Tech::Power3 => Some(Tech::Power2), Tech::Power4 => Some(Tech::Power3),
            Tech::War3 => Some(Tech::War2), Tech::War4 => Some(Tech::War3), _ => None,
        }
    }
    pub fn branch(self) -> usize { match self { Tech::Mining2 | Tech::Mining3 | Tech::Mining4 => 0, Tech::Power2 | Tech::Power3 | Tech::Power4 => 1, _ => 2 } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BKind { Core, Miner, Pole, Lamp, Smelter, Generator, Turret, Research, Electronics, Ammo, Geothermal, Storage, Wall }
pub const BUILD_ORDER: [BKind; 12] = [BKind::Miner, BKind::Pole, BKind::Lamp, BKind::Smelter, BKind::Generator, BKind::Turret, BKind::Research, BKind::Electronics, BKind::Ammo, BKind::Geothermal, BKind::Storage, BKind::Wall];

pub struct BDef {
    pub name: &'static str,
    pub cost: &'static [(ResKind, f32)],
    pub power: f32,
    pub hp: f32,
    pub hotkey: &'static str,
    pub desc: &'static str,
    pub recipe: &'static str,
    pub outputs: &'static [ResKind],
    pub requires: Option<Tech>,
}
pub fn bdef(kind: BKind) -> BDef {
    use BKind::*;
    match kind {
        Core => BDef { name: "Ядро колонии", cost: &[], power: 0.0, hp: 1400.0, hotkey: "", desc: "Склад, управление и аварийный генератор на 100 кВт.", recipe: "", outputs: &[], requires: None },
        Miner => BDef { name: "Автобур", cost: &[(ResKind::Iron, 15.0)], power: 20.0, hp: 180.0, hotkey: "1", desc: "Добывает руду. Подключите выход конвейером.", recipe: "", outputs: &[ResKind::Iron, ResKind::Copper, ResKind::Coal, ResKind::Crystal, ResKind::Titanium], requires: None },
        Pole => BDef { name: "Опора ЛЭП", cost: &[(ResKind::Copper, 8.0)], power: 0.0, hp: 130.0, hotkey: "2", desc: "Пролёт 12 тайлов, локальная разводка — 5.", recipe: "", outputs: &[], requires: None },
        Lamp => BDef { name: "Прожектор", cost: &[(ResKind::Iron, 5.0), (ResKind::Copper, 3.0)], power: 10.0, hp: 100.0, hotkey: "3", desc: "Освещает туннели. Турели стреляют только по освещённым целям.", recipe: "", outputs: &[], requires: None },
        Smelter => BDef { name: "Плавильня", cost: &[(ResKind::Iron, 25.0), (ResKind::Copper, 10.0)], power: 60.0, hp: 240.0, hotkey: "4", desc: "Переплавляет железо и уголь в сталь.", recipe: "2 Fe + 1 C → 1 сталь", outputs: &[ResKind::Steel], requires: None },
        Generator => BDef { name: "Угольный генератор", cost: &[(ResKind::Iron, 30.0), (ResKind::Copper, 15.0)], power: 0.0, hp: 260.0, hotkey: "5", desc: "190 кВт. Подайте уголь конвейером.", recipe: "1 уголь → 11 секунд работы", outputs: &[], requires: None },
        Turret => BDef { name: "Импульсная турель", cost: &[(ResKind::Iron, 30.0), (ResKind::Copper, 15.0)], power: 35.0, hp: 230.0, hotkey: "6", desc: "Атакует противников в освещённой зоне.", recipe: "", outputs: &[], requires: None },
        Research => BDef { name: "Исслед. терминал", cost: &[(ResKind::Iron, 30.0), (ResKind::Copper, 20.0)], power: 50.0, hp: 200.0, hotkey: "7", desc: "Открывает технологии. Требует питание.", recipe: "", outputs: &[], requires: None },
        Electronics => BDef { name: "Оптико-электронный цех", cost: &[(ResKind::Steel, 20.0), (ResKind::Copper, 20.0)], power: 90.0, hp: 230.0, hotkey: "8", desc: "Производит микросхемы.", recipe: "2 Cu + 1 Q → 1 микросхема", outputs: &[ResKind::Circuits], requires: Some(Tech::Mining3) },
        Ammo => BDef { name: "Сборочный цех", cost: &[(ResKind::Steel, 25.0), (ResKind::Iron, 20.0)], power: 75.0, hp: 250.0, hotkey: "9", desc: "Производит боеприпасы.", recipe: "1 сталь + 1 уголь → 2 боеприпаса", outputs: &[ResKind::Ammo], requires: Some(Tech::War2) },
        Geothermal => BDef { name: "Геотермальная станция", cost: &[(ResKind::Steel, 25.0), (ResKind::Circuits, 5.0)], power: 0.0, hp: 350.0, hotkey: "0", desc: "480 кВт рядом с лавовым разломом.", recipe: "", outputs: &[], requires: Some(Tech::Power3) },
        Storage => BDef { name: "Буферный склад", cost: &[(ResKind::Iron, 20.0)], power: 0.0, hp: 280.0, hotkey: "", desc: "Промежуточный приёмник конвейеров.", recipe: "", outputs: &[], requires: None },
        Wall => BDef { name: "Бронепереборка", cost: &[(ResKind::Iron, 8.0)], power: 0.0, hp: 550.0, hotkey: "", desc: "Сдерживает противника в узких туннелях.", recipe: "", outputs: &[], requires: None },
    }
}
impl BKind { pub fn def(self) -> BDef { bdef(self) } }

#[derive(Clone)]
pub struct Building {
    pub id: u32,
    pub kind: BKind,
    pub x: i32,
    pub y: i32,
    pub hp: f32,
    pub max_hp: f32,
    pub input: [f32; RES_COUNT],
    pub output: [f32; RES_COUNT],
    pub progress: f32,
    pub working: bool,
    pub active: bool,
    pub enabled: bool,
    pub powered: bool,
    pub power_factor: f32,
    pub tripped: bool,
    pub fuel: f32,
    pub angle: f32,
    pub fire_cd: f32,
    pub ore: Ore,
}
impl Building {
    fn new(id: u32, kind: BKind, x: i32, y: i32, ore: Ore) -> Self {
        let hp = kind.def().hp;
        Self { id, kind, x, y, hp, max_hp: hp, input: [0.0; 8], output: [0.0; 8], progress: 0.0, working: false, active: false, enabled: true, powered: false, power_factor: 0.0, tripped: false, fuel: 0.0, angle: 0.0, fire_cd: 0.0, ore }
    }
    pub fn pos(&self) -> Vec2 { Vec2::new(self.x as f32, self.y as f32) }
}

#[derive(Clone)]
pub struct Packet { pub res: ResKind, pub d: f32, pub amount: f32 }
#[derive(Clone)]
pub struct Link { pub id: u32, pub src: u32, pub dst: u32, pub path: Vec<Vec2>, pub length: f32, pub items: Vec<Packet>, pub tier: u8 }
#[derive(Clone)]
pub struct Designation { pub x: i32, pub y: i32, pub progress: f32, pub need: f32, pub drone: i32 }
#[derive(Clone)]
pub struct Drone { pub id: usize, pub pos: Vec2, pub job: Option<(i32, i32)>, pub angle: f32 }
#[derive(Clone)]
pub struct PlayerUnit { pub id: u32, pub kind: u8, pub pos: Vec2, pub path: Vec<Vec2>, pub hp: f32, pub max_hp: f32, pub speed: f32, pub damage: f32, pub range: f32, pub rate: f32, pub fire_cd: f32, pub selected: bool, pub angle: f32, pub lights_off: bool, pub target: Option<u32> }
#[derive(Clone)]
pub struct Enemy { pub id: u32, pub kind: u8, pub pos: Vec2, pub hp: f32, pub max_hp: f32, pub speed: f32, pub damage: f32, pub path: Vec<Vec2>, pub repath: f32, pub attack_cd: f32, pub angle: f32 }
#[derive(Clone)]
pub struct Nest { pub id: u32, pub x: i32, pub y: i32, pub hp: f32, pub active: bool, pub spawn: f32 }
#[derive(Clone)]
pub struct Particle { pub pos: Vec2, pub vel: Vec2, pub life: f32, pub max: f32, pub color: [f32; 3], pub size: f32 }
#[derive(Clone)]
pub struct Shot { pub a: Vec2, pub b: Vec2, pub life: f32, pub color: [f32; 3] }
#[derive(Clone)]
pub struct Floater { pub pos: Vec2, pub text: String, pub life: f32, pub color: [f32; 3] }
#[derive(Clone)]
pub struct PowerEdge { pub a: Vec2, pub b: Vec2, pub load: f32, pub overload: bool }
#[derive(Clone)]
pub struct LocalEdge { pub a: Vec2, pub b: Vec2 }
#[derive(Clone)]
pub struct PowerNet { pub gen: f32, pub demand: f32, pub capacity: f32, pub satisfaction: f32, pub overload: bool, pub buildings: Vec<u32> }
#[derive(Clone)]
pub struct ResearchState { pub tech: Tech, pub progress: f32 }
#[derive(Clone, PartialEq)]
pub enum MsgKind { Info, Success, Warning, Danger }
#[derive(Clone)]
pub struct GameMsg { pub title: String, pub text: String, pub kind: MsgKind }
#[derive(Clone)]
pub struct EventLine { pub time: f32, pub text: String, pub kind: MsgKind }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStatus { Playing, Won, Lost }

#[derive(Clone)]
struct HeapNode { f: f32, i: usize }
impl PartialEq for HeapNode { fn eq(&self, other: &Self) -> bool { self.i == other.i } }
impl Eq for HeapNode {}
impl PartialOrd for HeapNode { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }
impl Ord for HeapNode { fn cmp(&self, other: &Self) -> Ordering { other.f.total_cmp(&self.f).then_with(|| self.i.cmp(&other.i)) } }

#[derive(Resource)]
pub struct Game {
    pub tiles: Vec<Tile>,
    pub light: Vec<f32>,
    pub buildings: Vec<Building>,
    pub grid: Vec<i32>,
    pub links: Vec<Link>,
    pub units: Vec<PlayerUnit>,
    pub enemies: Vec<Enemy>,
    pub nests: Vec<Nest>,
    pub designations: Vec<Designation>,
    pub drones: Vec<Drone>,
    pub particles: Vec<Particle>,
    pub shots: Vec<Shot>,
    pub floaters: Vec<Floater>,
    pub stock: Stock,
    pub time: f32,
    pub started: bool,
    pub paused: bool,
    pub speed: f32,
    pub status: GameStatus,
    pub start: (i32, i32),
    pub enemy_core: (i32, i32),
    pub enemy_core_hp: f32,
    pub enemy_core_max: f32,
    pub selected_building: Option<u32>,
    pub research_done: [bool; 9],
    pub research: Option<ResearchState>,
    pub power_edges: Vec<PowerEdge>,
    pub local_edges: Vec<LocalEdge>,
    pub power_nets: Vec<PowerNet>,
    pub power_gen: f32,
    pub power_demand: f32,
    pub power_satisfaction: f32,
    pub ai_wave: u32,
    pub ai_timer: f32,
    pub next_id: u32,
    pub next_link: u32,
    pub stats_mined: u32,
    pub stats_built: u32,
    pub stats_kills: u32,
    pub stats_delivered: f32,
    pub messages: Vec<GameMsg>,
    pub events: Vec<EventLine>,
    pub flags: [bool; 6],
    pub seed: u32,
    rng_state: u64,
    power_timer: f32,
    light_timer: f32,
    logistics_timer: f32,
    overload_time: HashMap<u32, f32>,
}

impl Game {
    pub fn new(seed: u32) -> Self {
        let mut g = Self {
            tiles: vec![Tile { terrain: Terrain::Rock, ore: Ore::None, hard: 1, variant: 0, explored: false }; (MW * MH) as usize],
            light: vec![0.0; (MW * MH) as usize],
            buildings: vec![], grid: vec![-1; (MW * MH) as usize], links: vec![], units: vec![], enemies: vec![], nests: vec![],
            designations: vec![], drones: vec![], particles: vec![], shots: vec![], floaters: vec![], stock: Stock::default(), time: 0.0,
            started: false, paused: false, speed: 1.0, status: GameStatus::Playing, start: (12, 36), enemy_core: (MW - 13, 36), enemy_core_hp: 1800.0, enemy_core_max: 1800.0,
            selected_building: None, research_done: [false; 9], research: None, power_edges: vec![], local_edges: vec![], power_nets: vec![], power_gen: 0.0, power_demand: 0.0, power_satisfaction: 1.0,
            ai_wave: 0, ai_timer: 150.0, next_id: 1, next_link: 1, stats_mined: 0, stats_built: 0, stats_kills: 0, stats_delivered: 0.0,
            messages: vec![], events: vec![], flags: [false; 6], seed, rng_state: seed as u64 + 0x9E3779B97F4A7C15,
            power_timer: 0.0, light_timer: 0.0, logistics_timer: 0.0, overload_time: HashMap::new(),
        };
        g.generate_map();
        g.rebuild_grid();
        g.add_building(BKind::Core, g.start.0, g.start.1, true).ok();
        for id in 0..3 { g.drones.push(Drone { id, pos: Vec2::new(g.start.0 as f32 + 0.5, g.start.1 as f32), job: None, angle: 0.0 }); }
        g.recompute_power();
        g.compute_lighting();
        g.notify("ДОБРО ПОЖАЛОВАТЬ В СЕКТОР", "Постройте автобур на светящейся жиле. Бурение: B.", MsgKind::Info);
        g.log("Связь с Ядром восстановлена. Начните проходку.", MsgKind::Success);
        g
    }

    fn rand_static(state: &mut u64) -> f32 { *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17; (*state as f64 / u64::MAX as f64) as f32 }
    fn rand(&mut self) -> f32 { Self::rand_static(&mut self.rng_state) }
    fn rand_range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.rand() }
    pub fn idx(x: i32, y: i32) -> usize { (y * MW + x) as usize }
    pub fn inside(x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < MW && y < MH }
    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> { if Self::inside(x, y) { Some(&self.tiles[Self::idx(x, y)]) } else { None } }
    pub fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> { if Self::inside(x, y) { Some(&mut self.tiles[Self::idx(x, y)]) } else { None } }
    pub fn is_floor(&self, x: i32, y: i32) -> bool { self.tile(x, y).map(|t| t.terrain == Terrain::Floor).unwrap_or(false) }
    pub fn building_at(&self, x: i32, y: i32) -> Option<&Building> { if !Self::inside(x, y) { return None; } let i = self.grid[Self::idx(x, y)]; if i >= 0 { self.buildings.get(i as usize) } else { None } }
    pub fn building(&self, id: u32) -> Option<&Building> { self.buildings.iter().find(|b| b.id == id) }
    pub fn building_mut(&mut self, id: u32) -> Option<&mut Building> { self.buildings.iter_mut().find(|b| b.id == id) }
    pub fn has_tech(&self, tech: Tech) -> bool { self.research_done[tech.index()] }
    pub fn unlocked(&self, kind: BKind) -> bool { kind.def().requires.map(|t| self.has_tech(t)).unwrap_or(true) }
    pub fn notify(&mut self, title: &str, text: &str, kind: MsgKind) { self.messages.push(GameMsg { title: title.into(), text: text.into(), kind: kind.clone() }); self.log(text, kind); }
    pub fn log(&mut self, text: &str, kind: MsgKind) { self.events.insert(0, EventLine { time: self.time, text: text.into(), kind }); self.events.truncate(7); }

    fn generate_map(&mut self) {
        let perlin = Perlin::new(self.seed);
        for y in 0..MH { for x in 0..MW {
            let n = perlin.get([x as f64 * 0.075, y as f64 * 0.075]) * 0.65 + perlin.get([x as f64 * 0.19 + 30.0, y as f64 * 0.19]) * 0.35;
            let ridge = (perlin.get([x as f64 * 0.045 - 20.0, y as f64 * 0.045 + 50.0])).abs();
            let i = Self::idx(x, y);
            self.tiles[i].hard = if n > 0.18 { 2 } else { 1 };
            self.tiles[i].variant = ((x * 13 + y * 7 + self.seed as i32).rem_euclid(4)) as u8;
            if x < 2 || y < 2 || x >= MW - 2 || y >= MH - 2 || (ridge < 0.055 && n > -0.05) { self.tiles[i].hard = 3; }
        }}
        let cy = MH / 2;
        self.start = (12, cy); self.enemy_core = (MW - 13, cy);
        self.carve(12, cy, 7.3); self.carve(self.enemy_core.0, cy, 7.5);
        let mut caves = vec![];
        for _ in 0..13 {
            let mut x = 24 + (self.rand() * (MW - 42) as f32) as i32;
            let mut y = 7 + (self.rand() * (MH - 14) as f32) as i32;
            for s in 0..65 {
                let r = self.rand_range(1.3, 3.0); self.carve(x, y, r);
                if s % 12 == 0 { caves.push((x, y)); }
                x = (x + (self.rand() * 5.0) as i32 - 2).clamp(5, MW - 6);
                y = (y + (self.rand() * 5.0) as i32 - 2).clamp(5, MH - 6);
            }
        }
        for _ in 0..95 {
            let mut x = 4 + (self.rand() * (MW - 8) as f32) as i32;
            let mut y = 4 + (self.rand() * (MH - 8) as f32) as i32;
            let depth = x as f32 / MW as f32;
            let roll = self.rand();
            let ore = if depth > 0.67 && roll < 0.2 { Ore::Titanium } else if depth > 0.4 && roll < 0.38 { Ore::Crystal } else if roll < 0.57 { Ore::Coal } else if roll < 0.78 { Ore::Copper } else { Ore::Iron };
            for _ in 0..3 + (self.rand() * 8.0) as i32 {
                if x > 2 && y > 2 && x < MW - 3 && y < MH - 3 {
                    let i = Self::idx(x, y);
                    if self.tiles[i].terrain == Terrain::Rock && self.tiles[i].hard != 3 { self.tiles[i].ore = ore; }
                }
                x = (x + (self.rand() * 3.0) as i32 - 1).clamp(3, MW - 4);
                y = (y + (self.rand() * 3.0) as i32 - 1).clamp(3, MH - 4);
            }
        }
        for (x, y, ore) in [(8, cy - 2, Ore::Iron), (8, cy + 2, Ore::Coal), (15, cy - 3, Ore::Copper), (15, cy + 3, Ore::Iron), (17, cy, Ore::Coal)] {
            let i = Self::idx(x, y); self.tiles[i] = Tile { terrain: Terrain::Floor, ore, hard: 0, variant: 1, explored: false };
        }
        for _ in 0..7 {
            let cx = 40 + (self.rand() * (MW - 51) as f32) as i32;
            let cyy = 8 + (self.rand() * (MH - 16) as f32) as i32;
            for y in cyy - 2..=cyy + 2 { for x in cx - 3..=cx + 3 {
                if Self::inside(x, y) && ((x - cx) as f32).hypot((y - cyy) as f32 * 1.3) < 2.7 {
                    let i = Self::idx(x, y); self.tiles[i] = Tile { terrain: Terrain::Lava, ore: Ore::None, hard: 0, variant: 0, explored: false };
                }
            }}
        }
        let mut made = 0;
        for (x, y) in caves {
            if (x - self.start.0).abs() + (y - self.start.1).abs() > 25 && made < 7 {
                let spawn = 4.0 + self.rand() * 5.0;
                self.nests.push(Nest { id: self.next_id, x, y, hp: 160.0, active: false, spawn });
                self.next_id += 1; made += 1;
            }
        }
    }
    fn carve(&mut self, cx: i32, cy: i32, radius: f32) {
        let perlin = Perlin::new(self.seed + 9);
        for y in (cy - radius as i32 - 1)..=(cy + radius as i32 + 1) { for x in (cx - radius as i32 - 1)..=(cx + radius as i32 + 1) {
            if !Self::inside(x, y) || x < 2 || y < 2 || x >= MW - 2 || y >= MH - 2 { continue; }
            let wobble = 0.82 + (perlin.get([x as f64 * 0.23, y as f64 * 0.23]) as f32 + 1.0) * 0.15;
            if ((x - cx) as f32).hypot((y - cy) as f32) < radius * wobble {
                let i = Self::idx(x, y); self.tiles[i].terrain = Terrain::Floor; self.tiles[i].hard = 0; self.tiles[i].ore = Ore::None;
            }
        }}
    }
    pub fn rebuild_grid(&mut self) {
        self.grid.fill(-1);
        for (i, b) in self.buildings.iter().enumerate() { self.grid[Self::idx(b.x, b.y)] = i as i32; }
    }
    pub fn can_place(&self, kind: BKind, x: i32, y: i32) -> Result<(), String> {
        if kind == BKind::Core { return Err("Ядро уже размещено".into()); }
        if !Self::inside(x, y) || x < 1 || y < 1 || x >= MW - 1 || y >= MH - 1 { return Err("Край сектора".into()); }
        if !self.unlocked(kind) { return Err("Требуется исследование".into()); }
        if self.building_at(x, y).is_some() { return Err("Клетка занята".into()); }
        let t = self.tile(x, y).unwrap();
        if kind == BKind::Miner {
            let near = [(1,0),(-1,0),(0,1),(0,-1)].iter().any(|(dx,dy)| self.is_floor(x+dx,y+dy));
            if t.ore == Ore::None || !(t.terrain == Terrain::Floor || near) { return Err("Бур ставится на видимую рудную жилу".into()); }
        } else if kind == BKind::Geothermal {
            let lava = [(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,-1)].iter().any(|(dx,dy)| Self::inside(x+dx,y+dy) && self.tiles[Self::idx(x+dx,y+dy)].terrain == Terrain::Lava);
            if t.terrain != Terrain::Floor || !lava { return Err("Нужен пол рядом с лавой".into()); }
        } else if t.terrain != Terrain::Floor { return Err("Нужен открытый пол пещеры".into()); }
        let i = Self::idx(x, y);
        if self.light[i] < 0.12 && !t.explored { return Err("Территория не освещена".into()); }
        if !self.stock.can(kind.def().cost) { return Err("Недостаточно ресурсов".into()); }
        Ok(())
    }
    pub fn add_building(&mut self, kind: BKind, x: i32, y: i32, free: bool) -> Result<u32, String> {
        // Free placement bypasses costs and technology, not memory/grid safety.
        if !Self::inside(x, y) { return Err("Край сектора".into()); }
        if self.building_at(x, y).is_some() { return Err("Клетка занята".into()); }
        if !free { self.can_place(kind, x, y)?; self.stock.spend(kind.def().cost); }
        if kind == BKind::Miner && self.tiles[Self::idx(x, y)].terrain == Terrain::Rock {
            self.tiles[Self::idx(x, y)].terrain = Terrain::Floor; self.tiles[Self::idx(x, y)].hard = 0;
        }
        let ore = if kind == BKind::Miner { self.tiles[Self::idx(x, y)].ore } else { Ore::None };
        let id = self.next_id; self.next_id += 1;
        self.buildings.push(Building::new(id, kind, x, y, ore));
        self.rebuild_grid();
        if !free {
            self.stats_built += 1;
            match kind { BKind::Miner => self.flags[0] = true, BKind::Lamp => self.flags[2] = true, BKind::Smelter => self.flags[3] = true, _ => {} }
            self.burst(Vec2::new(x as f32, y as f32), [0.9, 0.6, 0.25], 10);
        }
        self.recompute_power(); self.compute_lighting();
        Ok(id)
    }
    pub fn remove_building(&mut self, id: u32) {
        let Some(b) = self.building(id).cloned() else { return };
        if b.kind == BKind::Core { self.notify("ДЕМОНТАЖ ЗАПРЕЩЁН", "Ядро невозможно демонтировать.", MsgKind::Warning); return; }
        let dead_links: Vec<u32> = self.links.iter().filter(|l| l.src == id || l.dst == id).map(|l| l.id).collect();
        for link in dead_links { self.destroy_link(link); }
        self.stock.refund(b.kind.def().cost, 0.5);
        self.burst(b.pos(), [0.8, 0.45, 0.2], 14);
        self.buildings.retain(|v| v.id != id);
        self.rebuild_grid(); self.recompute_power(); self.compute_lighting();
    }
    pub fn designate_mine(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> Result<usize, String> {
        let (ax, bx) = (x0.min(x1), x0.max(x1)); let (ay, by) = (y0.min(y1), y0.max(y1));
        if i64::from(bx) - i64::from(ax) >= 25 || i64::from(by) - i64::from(ay) >= 25 { return Err("Максимум 25×25 тайлов".into()); }
        let mut count = 0; let mut blocked = 0;
        for y in ay..=by { for x in ax..=bx {
            if !Self::inside(x, y) { continue; }
            let i = Self::idx(x, y); let t = &self.tiles[i];
            if t.terrain != Terrain::Rock || !t.explored { continue; }
            if t.hard == 3 { blocked += 1; continue; }
            if t.hard == 2 && !self.has_tech(Tech::Mining2) { blocked += 1; continue; }
            if !self.designations.iter().any(|d| d.x == x && d.y == y) {
                self.designations.push(Designation { x, y, progress: 0.0, need: if t.hard == 2 { 5.5 } else { 2.4 }, drone: -1 }); count += 1;
            }
        }}
        if count > 0 { Ok(count) } else if blocked > 0 { Err("Нужны «Алмазные коронки». Обсидиан неразрушим.".into()) } else { Err("Нет доступной породы в освещённой зоне".into()) }
    }
    fn update_mining(&mut self, dt: f32) {
        let valid: HashSet<(i32, i32)> = self.designations.iter().map(|d| (d.x, d.y)).collect();
        for d in &mut self.drones { if let Some(job) = d.job { if !valid.contains(&job) { d.job = None; } } }
        for di in 0..self.designations.len() {
            if self.designations[di].drone >= 0 && self.designations[di].drone as usize >= self.drones.len() { self.designations[di].drone = -1; }
            if self.designations[di].drone < 0 {
                let mut assigned = None;
                for drone in &mut self.drones {
                    if drone.job.map(|j| !valid.contains(&j)).unwrap_or(true) {
                        assigned = Some((drone.id, (self.designations[di].x, self.designations[di].y)));
                        drone.job = Some((self.designations[di].x, self.designations[di].y));
                        break;
                    }
                }
                if let Some((id, _)) = assigned { self.designations[di].drone = id as i32; }
            }
        }
        let speed = if self.has_tech(Tech::Mining3) { 1.65 } else if self.has_tech(Tech::Mining2) { 1.25 } else { 1.0 };
        let mut completed = vec![];
        let mut new_particles = vec![];
        for di in 0..self.drones.len() {
            let Some((x, y)) = self.drones[di].job else { continue };
            let Some(designation) = self.designations.iter().position(|d| d.x == x && d.y == y) else { self.drones[di].job = None; continue };
            let target = Vec2::new(x as f32, y as f32);
            let delta = target - self.drones[di].pos;
            let dd = delta.length();
            self.drones[di].angle = delta.y.atan2(delta.x);
            if dd > 0.65 {
                self.drones[di].pos += delta / dd * (dt * 4.8).min(dd);
            } else {
                self.designations[designation].progress += dt * speed;
                let roll = Self::rand_static(&mut self.rng_state);
                if roll < dt * 9.0 {
                    let vx = Self::rand_static(&mut self.rng_state) * 2.0 - 1.0;
                    let vy = Self::rand_static(&mut self.rng_state) * 2.0 - 1.0;
                    new_particles.push(Particle { pos: target, vel: Vec2::new(vx, vy), life: 0.5, max: 0.5, color: [0.9, 0.65, 0.3], size: 2.0 });
                }
                if self.designations[designation].progress >= self.designations[designation].need { completed.push((x, y)); }
            }
        }
        self.particles.extend(new_particles);
        for (x, y) in completed { self.complete_mining(x, y); }
    }
    fn complete_mining(&mut self, x: i32, y: i32) {
        let i = Self::idx(x, y); let ore = self.tiles[i].ore;
        self.tiles[i].terrain = Terrain::Floor; self.tiles[i].hard = 0; self.tiles[i].ore = Ore::None; self.tiles[i].explored = true;
        if let Some(d) = self.designations.iter().find(|d| d.x == x && d.y == y) { if d.drone >= 0 { if let Some(dr) = self.drones.get_mut(d.drone as usize) { dr.job = None; } } }
        self.designations.retain(|d| d.x != x || d.y != y); self.stats_mined += 1;
        if let Some(res) = ore.res() { let amount = if ore == Ore::Titanium { 4.0 } else { 6.0 }; self.stock.add(res, amount); self.floaters.push(Floater { pos: Vec2::new(x as f32, y as f32), text: format!("+{} {}", amount, res.short()), life: 2.0, color: [0.9, 0.75, 0.4] }); }
        self.burst(Vec2::new(x as f32, y as f32), [0.6, 0.55, 0.45], 12);
        if let Some(n) = self.nests.iter_mut().find(|n| !n.active && (n.x - x).abs() + (n.y - y).abs() < 8) { n.active = true; self.messages.push(GameMsg { title: "ГНЕЗДО ПРОБУЖДЕНО".into(), text: "Бурение нарушило покой пещерных тварей.".into(), kind: MsgKind::Danger }); }
        self.compute_lighting();
    }

    fn passable(&self, x: i32, y: i32, dig: bool) -> bool {
        if !Self::inside(x, y) { return false; }
        let t = &self.tiles[Self::idx(x, y)];
        if dig { return t.hard != 3 && t.terrain != Terrain::Lava; }
        if t.terrain != Terrain::Floor { return false; }
        let b = self.building_at(x, y); b.is_none() || b.unwrap().kind == BKind::Core
    }
    pub fn find_path(&self, start: (i32, i32), goal: (i32, i32), dig: bool) -> Option<Vec<Vec2>> {
        if !Self::inside(start.0, start.1) || !Self::inside(goal.0, goal.1) { return None; }
        if start == goal { return Some(vec![Vec2::new(start.0 as f32, start.1 as f32)]); }
        let total = (MW * MH) as usize; let mut came = vec![usize::MAX; total]; let mut score = vec![f32::INFINITY; total];
        let s = Self::idx(start.0, start.1); let g = Self::idx(goal.0, goal.1); let mut heap = BinaryHeap::new();
        score[s] = 0.0; heap.push(HeapNode { f: 0.0, i: s });
        let dirs = [(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)];
        while let Some(HeapNode { i, .. }) = heap.pop() {
            if i == g { let mut path = vec![]; let mut p = i; while p != usize::MAX { path.push(Vec2::new((p as i32 % MW) as f32, (p as i32 / MW) as f32)); p = came[p]; } path.reverse(); return Some(path); }
            let cx = i as i32 % MW; let cy = i as i32 / MW;
            for (dx, dy) in dirs {
                let (x, y) = (cx + dx, cy + dy); if !Self::inside(x, y) { continue; }
                if dx != 0 && dy != 0 && (!self.passable(cx + dx, cy, dig) || !self.passable(cx, cy + dy, dig)) { continue; }
                let ni = Self::idx(x, y); if !self.passable(x, y, dig) && ni != g { continue; }
                let rock = self.tiles[ni].terrain == Terrain::Rock;
                let step = if dx != 0 && dy != 0 { 1.414 } else { 1.0 } * if dig && rock { 6.0 + self.tiles[ni].hard as f32 * 3.0 } else { 1.0 };
                let ns = score[i] + step;
                if ns < score[ni] { came[ni] = i; score[ni] = ns; let h = ((goal.0 - x) as f32).hypot((goal.1 - y) as f32); heap.push(HeapNode { f: ns + h, i: ni }); }
            }
        }
        None
    }
    fn line_clear(&self, a: Vec2, b: Vec2) -> bool {
        let d = a.distance(b); let steps = (d * 4.0).ceil() as i32;
        for s in 1..steps { let p = a.lerp(b, s as f32 / steps as f32); if !self.passable(p.x.round() as i32, p.y.round() as i32, false) { return false; } }
        true
    }
    fn smooth_path(&self, path: Vec<Vec2>) -> Vec<Vec2> {
        if path.len() < 3 { return path; }
        let mut out = vec![path[0]]; let mut anchor = 0;
        while anchor < path.len() - 1 {
            let mut next = anchor + 1;
            for j in (anchor + 2..path.len()).rev() { if self.line_clear(path[anchor], path[j]) { next = j; break; } }
            out.push(path[next]); anchor = next;
        }
        out
    }
    pub fn create_links(&mut self, sources: &[u32], target: u32) -> Result<usize, String> {
        if self.building(target).is_none() { return Err("Нет приёмника".into()); }
        let mut paths = vec![]; let mut total = 0.0;
        let mut seen = HashSet::new();
        for src in sources {
            if !seen.insert(*src) { continue; }
            let Some(b) = self.building(*src) else { continue };
            if *src == target || b.kind.def().outputs.is_empty() { continue; }
            let Some(raw) = self.find_path((b.x, b.y), (self.building(target).unwrap().x, self.building(target).unwrap().y), false) else { continue };
            let path = self.smooth_path(raw); let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
            if length > 70.0 { continue; }
            let cost = (length / 4.0).ceil() + 2.0; total += cost; paths.push((*src, path, length));
        }
        if paths.is_empty() { return Err("Конвейеру нужен открытый проход".into()); }
        if self.stock.get(ResKind::Iron) < total { return Err(format!("Нужно {} железа", total)); }
        self.stock.add(ResKind::Iron, -total);
        let mut made = 0;
        for (src, path, length) in paths {
            if let Some(old) = self.links.iter().find(|l| l.src == src).map(|l| l.id) { self.destroy_link(old); }
            self.links.push(Link { id: self.next_link, src, dst: target, path, length, items: vec![], tier: if self.has_tech(Tech::Power2) { 2 } else { 1 } });
            self.next_link += 1; made += 1;
        }
        self.flags[1] = true; Ok(made)
    }
    fn destroy_link(&mut self, id: u32) {
        if let Some(l) = self.links.iter().find(|l| l.id == id) { for p in &l.items { self.stock.add(p.res, p.amount); } }
        self.links.retain(|l| l.id != id);
    }
    fn deliver(&mut self, target: u32, res: ResKind, amount: f32) {
        let Some(b) = self.building_mut(target) else { return };
        if b.kind == BKind::Core || b.kind == BKind::Storage { self.stock.add(res, amount); self.stats_delivered += amount; }
        else { b.input[res.index()] = (b.input[res.index()] + amount).min(60.0); self.stats_delivered += amount; }
    }
    fn update_logistics(&mut self, dt: f32) {
        self.logistics_timer += dt;
        let mut arrivals = vec![];
        for l in &mut self.links {
            let speed = if l.tier == 2 { 2.7 } else { 1.75 };
            for p in &mut l.items { p.d += speed * dt; }
            for p in l.items.iter().filter(|p| p.d >= l.length) { arrivals.push((l.dst, p.res, p.amount)); }
            l.items.retain(|p| p.d < l.length);
        }
        for (dst, res, amount) in arrivals { self.deliver(dst, res, amount); }
        if self.logistics_timer < 0.35 { return; }
        self.logistics_timer = 0.0;
        for l in &mut self.links {
            let Some(src) = self.buildings.iter_mut().find(|b| b.id == l.src) else { continue };
            if l.items.len() > 20 { continue; }
            for res in ALL_RES { let i = res.index(); if src.output[i] >= 1.0 { src.output[i] -= 1.0; l.items.push(Packet { res, d: 0.0, amount: 1.0 }); break; } }
        }
    }
    pub fn recompute_power(&mut self) {
        if self.buildings.is_empty() { return; }
        let n = self.buildings.len(); let mut uf = UnionFind::<usize>::new(n);
        let ids: Vec<u32> = self.buildings.iter().map(|b| b.id).collect();
        let index = |id: u32| ids.iter().position(|v| *v == id).unwrap();
        let poles: Vec<usize> = self.buildings.iter().enumerate().filter(|(_,b)| b.kind == BKind::Pole || b.kind == BKind::Core).map(|(i,_)| i).collect();
        let range = if self.has_tech(Tech::Power2) { 22.0 } else { 12.0 };
        let mut raw_edges = vec![];
        for ai in 0..poles.len() { for bi in ai + 1..poles.len() {
            let a = &self.buildings[poles[ai]]; let b = &self.buildings[poles[bi]]; let d = a.pos().distance(b.pos());
            if d <= range { uf.union(poles[ai], poles[bi]); raw_edges.push((a.id, b.id, d)); }
        }}
        self.local_edges.clear();
        for i in 0..n {
            let b = &self.buildings[i]; if b.kind == BKind::Pole || b.kind == BKind::Core { continue; }
            let mut best = None; let mut bd = 5.1;
            for p in &poles { let d = b.pos().distance(self.buildings[*p].pos()); if d <= bd { bd = d; best = Some(*p); } }
            if let Some(p) = best { uf.union(i, p); self.local_edges.push(LocalEdge { a: self.buildings[p].pos(), b: b.pos() }); }
        }
        let mut nets: HashMap<usize, PowerNet> = HashMap::new();
        for i in 0..n { let root = uf.find(i); let b = &self.buildings[i]; let net = nets.entry(root).or_insert(PowerNet { gen: 0.0, demand: 0.0, capacity: if self.has_tech(Tech::Power2) { 800.0 } else { 300.0 }, satisfaction: 1.0, overload: false, buildings: vec![] });
            net.buildings.push(b.id);
            if b.kind == BKind::Core { net.gen += if self.has_tech(Tech::Power4) { 150.0 } else { 100.0 }; }
            if b.kind == BKind::Generator && b.fuel > 0.0 { net.gen += if self.has_tech(Tech::Power4) { 280.0 } else { 190.0 }; }
            if b.kind == BKind::Geothermal { net.gen += if self.has_tech(Tech::Power4) { 700.0 } else { 480.0 }; }
            if b.kind.def().power > 0.0 && b.enabled && !b.tripped { net.demand += b.kind.def().power; }
            if b.kind == BKind::Pole { net.capacity += 50.0; }
        }
        self.power_gen = 0.0; self.power_demand = 0.0;
        let mut net_list: Vec<(usize, PowerNet)> = nets.into_iter().collect();
        net_list.sort_unstable_by_key(|(root, _)| *root);
        for (root, net) in net_list.iter_mut() {
            let wire: f32 = raw_edges.iter().filter(|(a,_,_)| uf.find(index(*a)) == *root).map(|(_,_,l)| *l).sum();
            let mut loss = (wire * 0.002).min(0.3); if self.has_tech(Tech::Power3) { loss *= 0.15; }
            net.gen *= 1.0 - loss; net.satisfaction = if net.demand > 0.0 { (net.gen / net.demand).min(1.0) } else { 1.0 }; net.overload = net.demand > net.capacity;
            self.power_gen += net.gen; self.power_demand += net.demand;
            for id in &net.buildings { if let Some(b) = self.building_mut(*id) { b.power_factor = net.satisfaction; b.powered = net.gen > 0.0 && net.satisfaction > 0.04 && !b.tripped; } }
        }
        self.power_satisfaction = if self.power_demand > 0.0 { (self.power_gen / self.power_demand).min(1.0) } else { 1.0 };
        self.power_edges = raw_edges.iter().map(|(a,b,_)| {
            let ba = self.building(*a).unwrap(); let bb = self.building(*b).unwrap();
            let root = uf.find(index(*a));
            let net = net_list.iter().find(|(r,_)| *r == root).map(|(_,n)| n);
            PowerEdge { a: ba.pos(), b: bb.pos(), load: net.map(|n| n.demand / n.capacity.max(1.0)).unwrap_or(0.0), overload: net.map(|n| n.overload).unwrap_or(false) }
        }).collect();
        self.power_nets = net_list.into_iter().map(|(_,n)| n).collect();
    }
    fn update_production(&mut self, dt: f32) {
        let mut power_dirty = false;
        let mining4 = self.has_tech(Tech::Mining4);
        for i in 0..self.buildings.len() {
            let b = &mut self.buildings[i]; b.active = false;
            if b.kind == BKind::Generator {
                let was = b.fuel > 0.0; b.fuel = (b.fuel - dt).max(0.0);
                if b.fuel <= 0.0 && b.input[ResKind::Coal.index()] >= 1.0 && b.enabled { b.input[ResKind::Coal.index()] -= 1.0; b.fuel = 11.0; }
                if was != (b.fuel > 0.0) { power_dirty = true; }
            }
            if !b.enabled || b.tripped || !b.powered { continue; }
            let rate = b.power_factor;
            match b.kind {
                BKind::Miner => {
                    let Some(res) = b.ore.res() else { continue };
                    if b.output[res.index()] < 12.0 { b.progress += dt * rate; b.active = true; let cycle = if mining4 { 1.6 } else { 2.2 }; if b.progress >= cycle { b.progress = 0.0; b.output[res.index()] += 1.0; } }
                }
                BKind::Smelter => {
                    if !b.working && b.input[0] >= 2.0 && b.input[2] >= 1.0 && b.output[ResKind::Steel.index()] < 10.0 { b.input[0] -= 2.0; b.input[2] -= 1.0; b.working = true; b.progress = 0.0; }
                    if b.working { b.progress += dt * rate; b.active = true; if b.progress >= 4.0 { b.progress = 0.0; b.working = false; b.output[ResKind::Steel.index()] += 1.0; } }
                }
                BKind::Electronics => {
                    if !b.working && b.input[ResKind::Copper.index()] >= 2.0 && b.input[ResKind::Crystal.index()] >= 1.0 && b.output[ResKind::Circuits.index()] < 10.0 { b.input[ResKind::Copper.index()] -= 2.0; b.input[ResKind::Crystal.index()] -= 1.0; b.working = true; b.progress = 0.0; }
                    if b.working { b.progress += dt * rate; b.active = true; if b.progress >= 5.0 { b.progress = 0.0; b.working = false; b.output[ResKind::Circuits.index()] += 1.0; } }
                }
                BKind::Ammo => {
                    if !b.working && b.input[ResKind::Steel.index()] >= 1.0 && b.input[ResKind::Coal.index()] >= 1.0 && b.output[ResKind::Ammo.index()] < 15.0 { b.input[ResKind::Steel.index()] -= 1.0; b.input[ResKind::Coal.index()] -= 1.0; b.working = true; b.progress = 0.0; }
                    if b.working { b.progress += dt * rate; b.active = true; if b.progress >= 3.5 { b.progress = 0.0; b.working = false; b.output[ResKind::Ammo.index()] += 2.0; } }
                }
                _ => {}
            }
        }
        if power_dirty { self.recompute_power(); }
    }
    pub fn start_research(&mut self, tech: Tech) -> Result<(), String> {
        if self.research.is_some() { return Err("Уже ведётся исследование".into()); }
        if self.has_tech(tech) { return Err("Технология уже открыта".into()); }
        if let Some(req) = tech.requires() { if !self.has_tech(req) { return Err("Сначала исследуйте предыдущий уровень".into()); } }
        if !self.buildings.iter().any(|b| b.kind == BKind::Research && b.powered && b.enabled) { return Err("Постройте и запитайте терминал".into()); }
        if !self.stock.can(tech.cost()) { return Err("Недостаточно ресурсов".into()); }
        self.stock.spend(tech.cost()); self.research = Some(ResearchState { tech, progress: 0.0 }); Ok(())
    }
    fn update_research(&mut self, dt: f32) {
        if !self.buildings.iter().any(|b| b.kind == BKind::Research && b.powered && b.enabled) { return; }
        let Some(r) = &mut self.research else { return };
        r.progress += dt;
        if r.progress >= r.tech.time() { let tech = r.tech; self.research = None; self.research_done[tech.index()] = true; self.flags[4] = true; self.notify("ТЕХНОЛОГИЯ ОТКРЫТА", tech.name(), MsgKind::Success); self.recompute_power(); self.compute_lighting(); }
    }
    pub fn compute_lighting(&mut self) {
        self.light.fill(0.0);
        let mut sources = vec![];
        for b in &self.buildings {
            let mut radius = 0.0; let mut intensity = 0.0;
            match b.kind {
                BKind::Core => { radius = 9.0; intensity = 1.0; }
                BKind::Lamp if b.powered => { radius = if self.has_tech(Tech::Power2) { 9.0 } else { 7.0 }; intensity = b.power_factor; }
                BKind::Smelter if b.active => { radius = 3.0; intensity = 0.55; }
                BKind::Geothermal => { radius = 3.0; intensity = 0.45; }
                BKind::Miner if b.active => { radius = 1.7; intensity = 0.25; }
                BKind::Turret if b.powered => { radius = 2.0; intensity = 0.25; }
                _ => {}
            }
            if radius > 0.0 { sources.push((b.x, b.y, radius, intensity)); }
        }
        for u in &self.units { if !u.lights_off { sources.push((u.pos.x.round() as i32, u.pos.y.round() as i32, 4.5, 0.8)); } }
        for (x, y, r, i) in sources { self.cast_light(x, y, r, i); }
        for y in 0..MH { for x in 0..MW { let idx = Self::idx(x, y); if self.tiles[idx].terrain == Terrain::Lava && self.tiles[idx].explored { self.light[idx] = self.light[idx].max(0.35); } } }
        for i in 0..self.light.len() { if self.light[i] > 0.18 { self.tiles[i].explored = true; } }
    }
    fn cast_light(&mut self, sx: i32, sy: i32, radius: f32, intensity: f32) {
        let r = radius.ceil() as i32;
        for y in sy - r..=sy + r { for x in sx - r..=sx + r {
            if !Self::inside(x, y) { continue; }
            let d = ((x - sx) as f32).hypot((y - sy) as f32); if d > radius || !self.light_line(sx, sy, x, y) { continue; }
            let i = Self::idx(x, y); self.light[i] = self.light[i].max(intensity * (1.0 - d / (radius + 1.0)));
        }}
    }
    fn light_line(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let d = ((x1 - x0) as f32).hypot((y1 - y0) as f32); let steps = (d * 3.0).ceil() as i32;
        for s in 1..steps { let t = s as f32 / steps as f32; let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32; let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32; if (x != x1 || y != y1) && Self::inside(x, y) && self.tiles[Self::idx(x, y)].terrain == Terrain::Rock { return false; } }
        true
    }
    pub fn produce_unit(&mut self, mech: bool) -> Result<(), String> {
        let (name, cost, hp, speed, damage, range, rate) = if mech {
            if !self.has_tech(Tech::War2) { return Err("Требуется «Бронетехника»".into()); }
            ("Бастион", &[(ResKind::Steel, 18.0), (ResKind::Circuits, 4.0)][..], 300.0, 1.55, 34.0, 6.5, 0.8)
        } else { ("Странник", &[(ResKind::Iron, 25.0), (ResKind::Copper, 10.0)][..], 120.0, 2.5, 14.0, 5.5, 0.48) };
        if !self.stock.can(cost) { return Err(format!("{} — недостаточно ресурсов", name)); }
        let core = self.buildings.iter().find(|b| b.kind == BKind::Core).cloned().ok_or("Нет Ядра")?;
        self.stock.spend(cost);
        let spot = [(1,0),(0,1),(-1,0),(0,-1),(1,1),(-1,1)].iter().map(|(dx,dy)| (core.x+dx,core.y+dy)).find(|(x,y)| self.is_floor(*x,*y) && self.building_at(*x,*y).is_none()).unwrap_or((core.x,core.y));
        self.units.push(PlayerUnit { id: self.next_id, kind: if mech { 1 } else { 0 }, pos: Vec2::new(spot.0 as f32, spot.1 as f32), path: vec![], hp, max_hp: hp, speed, damage, range, rate, fire_cd: 0.0, selected: false, angle: 0.0, lights_off: false, target: None });
        self.next_id += 1; self.flags[5] = true; self.notify("ЮНИТ ГОТОВ", name, MsgKind::Success); Ok(())
    }
    pub fn command_units(&mut self, pos: Vec2, attack: Option<u32>) {
        let selected: Vec<u32> = self.units.iter().filter(|u| u.selected).map(|u| u.id).collect();
        if selected.is_empty() { return; }
        for (n, id) in selected.into_iter().enumerate() {
            let start = self.units.iter().find(|u| u.id == id).map(|u| (u.pos.x.round() as i32, u.pos.y.round() as i32));
            if let Some(start) = start {
                let goal = (pos.x.round() as i32 + (n % 3) as i32 - 1, pos.y.round() as i32 + (n / 3) as i32 - 1);
                let path = if attack.is_none() { self.find_path(start, goal, false).unwrap_or_default() } else { vec![] };
                if let Some(u) = self.units.iter_mut().find(|u| u.id == id) { u.target = attack; if attack.is_none() { u.path = path; } }
            }
        }
    }
    fn update_units(&mut self, dt: f32) {
        let damage_mul = if self.has_tech(Tech::War4) { 1.75 } else { 1.0 } * if self.has_tech(Tech::War3) { 1.25 } else { 1.0 };
        let speed_mul = if self.has_tech(Tech::War3) { 1.15 } else { 1.0 };
        let mut kills = vec![]; let mut shots = vec![]; let mut won = false;
        for u in &mut self.units {
            u.fire_cd -= dt;
            let mut target = u.target.and_then(|id| self.enemies.iter().find(|e| e.id == id).cloned());
            if target.is_none() { target = self.enemies.iter().filter(|e| e.pos.distance(u.pos) < u.range + 1.5 && self.light[Self::idx((e.pos.x.round() as i32).clamp(0, MW - 1), (e.pos.y.round() as i32).clamp(0, MH - 1))] > 0.12).min_by(|a,b| a.pos.distance(u.pos).total_cmp(&b.pos.distance(u.pos))).cloned(); }
            if let Some(t) = target {
                u.target = Some(t.id); let d = u.pos.distance(t.pos); u.angle = (t.pos.y-u.pos.y).atan2(t.pos.x-u.pos.x);
                if d <= u.range && u.fire_cd <= 0.0 { let dmg = u.damage * damage_mul; shots.push(Shot { a: u.pos, b: t.pos, life: 0.12, color: [0.5, 0.9, 0.95] }); if let Some(e) = self.enemies.iter_mut().find(|e| e.id == t.id) { e.hp -= dmg; if e.hp <= 0.0 { kills.push(e.id); } } u.fire_cd = u.rate; }
            } else if self.enemy_core_hp > 0.0 && u.pos.distance(Vec2::new(self.enemy_core.0 as f32, self.enemy_core.1 as f32)) < u.range + 1.0 {
                u.angle = ((self.enemy_core.1 as f32)-u.pos.y).atan2(self.enemy_core.0 as f32-u.pos.x);
                if u.fire_cd <= 0.0 { let dmg = u.damage * damage_mul; shots.push(Shot { a: u.pos, b: Vec2::new(self.enemy_core.0 as f32, self.enemy_core.1 as f32), life: 0.12, color: [0.5, 0.9, 0.95] }); self.enemy_core_hp -= dmg; u.fire_cd = u.rate; if self.enemy_core_hp <= 0.0 { won = true; } }
            } else if u.path.len() > 1 {
                let node = u.path[1]; let delta = node - u.pos; let dd = delta.length();
                if dd < 0.08 { u.pos = node; u.path.remove(0); } else { let step = (u.speed * speed_mul * dt).min(dd); u.pos += delta / dd * step; u.angle = delta.y.atan2(delta.x); }
            }
        }
        for id in kills { if let Some(e) = self.enemies.iter().find(|e| e.id == id) { self.burst(e.pos, [0.8, 0.25, 0.16], 14); } self.enemies.retain(|e| e.id != id); self.stats_kills += 1; }
        self.shots.extend(shots); if won { self.status = GameStatus::Won; }
        self.units.retain(|u| u.hp > 0.0);
    }
    fn spawn_enemy(&mut self, x: f32, y: f32, brute: bool) {
        let hp = if brute { 300.0 } else { 85.0 };
        self.enemies.push(Enemy { id: self.next_id, kind: if brute { 1 } else { 0 }, pos: Vec2::new(x, y), hp, max_hp: hp, speed: if brute { 0.85 } else { 1.3 }, damage: if brute { 30.0 } else { 12.0 }, path: vec![], repath: 0.0, attack_cd: 0.0, angle: 0.0 }); self.next_id += 1;
    }
    fn update_ai(&mut self, dt: f32) {
        self.ai_timer -= dt;
        if self.ai_timer <= 0.0 {
            self.ai_wave += 1; let count = (3 + self.ai_wave).min(10);
            for i in 0..count { let x = self.enemy_core.0 as f32 + self.rand_range(-1.5, 1.5); let y = self.enemy_core.1 as f32 + self.rand_range(-1.5, 1.5); self.spawn_enemy(x, y, self.ai_wave % 4 == 0 && i == 0); }
            self.notify("СЕЙСМИЧЕСКИЙ КОНТАКТ", &format!("Волна {}: противник роет ход к Ядру.", self.ai_wave), MsgKind::Danger);
            self.ai_timer = (125.0 - self.ai_wave as f32 * 5.0).max(65.0);
        }
        let active: Vec<u32> = self.nests.iter().filter(|n| n.active).map(|n| n.id).collect();
        for id in active {
            let mut spawn_at = None;
            if let Some(n) = self.nests.iter_mut().find(|n| n.id == id) {
                n.spawn -= dt;
                if n.spawn <= 0.0 && self.enemies.len() < 45 { spawn_at = Some((n.x as f32, n.y as f32)); }
            }
            if let Some((x, y)) = spawn_at {
                let delay = 12.0 + self.rand() * 8.0;
                if let Some(n) = self.nests.iter_mut().find(|n| n.id == id) { n.spawn = delay; }
                self.spawn_enemy(x, y, false);
            }
        }
    }
    fn update_enemies(&mut self, dt: f32) {
        let Some(core) = self.buildings.iter().find(|b| b.kind == BKind::Core).cloned() else { return };
        let mut shots = vec![];
        let mut destroyed = vec![];
        let mut lost = false;
        for ei in 0..self.enemies.len() {
            let pos = self.enemies[ei].pos;
            let near = self.buildings.iter()
                .filter(|b| b.pos().distance(pos) < 5.5 && self.tiles[Self::idx((pos.x.round() as i32).clamp(0, MW-1), (pos.y.round() as i32).clamp(0, MH-1))].terrain == Terrain::Floor)
                .min_by(|a,b| a.pos().distance(pos).total_cmp(&b.pos().distance(pos))).cloned();
            let target_unit = self.units.iter().filter(|u| u.pos.distance(pos) < 1.1).min_by(|a,b| a.pos.distance(pos).total_cmp(&b.pos.distance(pos))).map(|u| (u.id, u.pos));
            let need_path = self.enemies[ei].repath <= 0.0 || self.enemies[ei].path.is_empty();
            let new_path = if need_path {
                self.find_path((pos.x.round() as i32, pos.y.round() as i32), (core.x, core.y), true).unwrap_or_default()
            } else { vec![] };
            let repath_random = Self::rand_static(&mut self.rng_state);
            let e = &mut self.enemies[ei];
            e.attack_cd -= dt;
            e.repath -= dt;
            if let Some(b) = near {
                if b.pos().distance(e.pos) < 1.25 {
                    if e.attack_cd <= 0.0 {
                        e.attack_cd = 1.0;
                        shots.push(Shot { a: e.pos, b: b.pos(), life: 0.15, color: [1.0,0.3,0.2] });
                        if let Some(bb) = self.buildings.iter_mut().find(|v| v.id == b.id) { bb.hp -= e.damage; if bb.hp <= 0.0 { destroyed.push(bb.id); } }
                    }
                    continue;
                }
            }
            if let Some((id, upos)) = target_unit {
                if e.attack_cd <= 0.0 {
                    e.attack_cd = 0.9;
                    if let Some(u) = self.units.iter_mut().find(|u| u.id == id) { u.hp -= e.damage; shots.push(Shot { a: e.pos, b: upos, life: 0.15, color: [1.0,0.3,0.2] }); }
                }
                continue;
            }
            if need_path { e.path = new_path; e.repath = 4.0 + repath_random * 3.0; }
            if e.path.len() > 1 {
                let node = e.path[1];
                let delta = node - e.pos;
                let dd = delta.length();
                e.angle = delta.y.atan2(delta.x);
                let digging = self.tiles[Self::idx(node.x as i32, node.y as i32)].terrain == Terrain::Rock;
                let speed = e.speed * if digging { 0.32 } else { 1.0 };
                if dd < 0.08 {
                    e.pos = node;
                    e.path.remove(0);
                    let i = Self::idx(node.x as i32, node.y as i32);
                    if digging && self.tiles[i].hard != 3 { self.tiles[i].terrain = Terrain::Floor; self.tiles[i].hard = 0; self.tiles[i].ore = Ore::None; }
                } else { e.pos += delta / dd * (speed * dt).min(dd); }
            }
        }
        for &id in &destroyed {
            if let Some(b) = self.building(id).cloned() {
                if b.kind == BKind::Core { lost = true; }
                else {
                    self.burst(b.pos(), [1.0,0.35,0.15], 24);
                    self.buildings.retain(|v| v.id != id);
                    self.notify("ПОСТРОЙКА УНИЧТОЖЕНА", b.kind.def().name, MsgKind::Danger);
                }
            }
        }
        if !destroyed.is_empty() { self.rebuild_grid(); self.recompute_power(); }
        self.shots.extend(shots);
        if lost { self.status = GameStatus::Lost; }
    }
    fn update_turrets(&mut self, dt: f32) {
        let mut shots = vec![]; let mut kills = vec![];
        for b in &mut self.buildings {
            if b.kind != BKind::Turret || !b.powered || !b.enabled || b.tripped { continue; }
            b.fire_cd -= dt;
            let target = self.enemies.iter().filter(|e| e.pos.distance(b.pos()) < 8.5 && self.light[Self::idx((e.pos.x.round() as i32).clamp(0, MW - 1),(e.pos.y.round() as i32).clamp(0, MH - 1))] > 0.18).min_by(|e1,e2| e1.pos.distance(b.pos()).total_cmp(&e2.pos.distance(b.pos()))).cloned();
            if let Some(t) = target { b.angle = (t.pos.y-b.y as f32).atan2(t.pos.x-b.x as f32); if b.fire_cd <= 0.0 { b.fire_cd = 0.55; shots.push(Shot { a: b.pos(), b: t.pos, life: 0.12, color: [1.0,0.7,0.35] }); if let Some(e) = self.enemies.iter_mut().find(|e| e.id == t.id) { e.hp -= 18.0; if e.hp <= 0.0 { kills.push(e.id); } } } }
        }
        for id in kills { if let Some(e) = self.enemies.iter().find(|e| e.id == id) { self.burst(e.pos, [0.8,0.25,0.16], 12); } self.enemies.retain(|e| e.id != id); self.stats_kills += 1; }
        self.shots.extend(shots);
    }
    pub fn burst(&mut self, pos: Vec2, color: [f32; 3], count: u32) {
        for _ in 0..count {
            let a = self.rand() * std::f32::consts::TAU;
            let s = self.rand_range(0.3, 2.0);
            let life = self.rand_range(0.35, 1.0);
            let size = self.rand_range(1.0, 3.5);
            self.particles.push(Particle { pos, vel: Vec2::new(a.cos()*s, a.sin()*s), life, max: 1.0, color, size });
        }
    }
    fn update_effects(&mut self, dt: f32) {
        for p in &mut self.particles { p.life -= dt; p.pos += p.vel * dt; p.vel *= 0.96; }
        self.particles.retain(|p| p.life > 0.0);
        for s in &mut self.shots { s.life -= dt; } self.shots.retain(|s| s.life > 0.0);
        for f in &mut self.floaters { f.life -= dt; f.pos.y += dt * 0.35; } self.floaters.retain(|f| f.life > 0.0);
    }
    pub fn objective_step(&self) -> usize {
        let any = |k: BKind| self.buildings.iter().any(|b| b.kind == k);
        if !(self.flags[0] || any(BKind::Miner)) { 0 }
        else if !self.flags[1] { 1 }
        else if !(self.flags[2] || any(BKind::Lamp)) { 2 }
        else if !(self.flags[3] || any(BKind::Smelter)) { 3 }
        else if !self.flags[4] { 4 }
        else if !self.flags[5] { 5 }
        else { 6 }
    }
    pub fn update(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || !self.started || self.paused || self.status != GameStatus::Playing { return; }
        self.time += dt;
        self.update_mining(dt); self.update_production(dt); self.update_logistics(dt); self.update_research(dt); self.update_ai(dt); self.update_turrets(dt); self.update_units(dt); self.update_enemies(dt); self.update_effects(dt);
        self.light_timer += dt; self.power_timer += dt;
        if self.light_timer > 0.22 { self.light_timer = 0.0; self.compute_lighting(); }
        if self.power_timer > 1.0 { self.power_timer = 0.0; self.recompute_power(); }
        let overloaded: Vec<(u32, Vec<u32>)> = self.power_nets.iter().enumerate().filter(|(_,n)| n.overload).map(|(i,n)| (i as u32, n.buildings.clone())).collect();
        for (key, buildings) in overloaded {
            let t = self.overload_time.entry(key).or_insert(0.0); *t += dt;
            if *t > 14.0 {
                *t = 0.0;
                let trip = buildings.iter().filter_map(|id| self.building(*id)).filter(|b| b.kind.def().power > 0.0 && !b.tripped).max_by(|a,b| a.kind.def().power.total_cmp(&b.kind.def().power)).map(|b| (b.id, b.kind.def().name));
                if let Some((id, name)) = trip {
                    if let Some(b) = self.building_mut(id) { b.tripped = true; }
                    self.notify("ЗАЩИТА ОТ ПЕРЕГРУЗКИ", &format!("{} отключён.", name), MsgKind::Warning);
                }
                self.recompute_power();
            }
        }
    }
}