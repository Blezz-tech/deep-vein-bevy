//! Deep Vein Logistics — определения: ресурсы, здания, рецепты, юниты, древо технологий.
//! Чистый Rust без зависимостей от движка: используется и Bevy-оболочкой, и WASM-сборкой.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Item {
    IronOre = 0, Coal, CopperOre, Crystal, TitaniumOre,
    IronIngot, CopperIngot, Steel, Microchip, Ammo, Fuel, Chassis, Gun,
}
pub const ITEM_COUNT: usize = 13;
pub const ITEMS: [Item; ITEM_COUNT] = [
    Item::IronOre, Item::Coal, Item::CopperOre, Item::Crystal, Item::TitaniumOre,
    Item::IronIngot, Item::CopperIngot, Item::Steel, Item::Microchip, Item::Ammo,
    Item::Fuel, Item::Chassis, Item::Gun,
];
pub const ITEM_NAMES: [&str; ITEM_COUNT] = [
    "Железная руда", "Уголь", "Медная руда", "Кристаллы", "Титановая руда",
    "Железные слитки", "Медные слитки", "Сталь", "Микросхемы", "Боеприпасы",
    "Топливо", "Шасси", "Орудия",
];
pub const ITEM_SHORT: [&str; ITEM_COUNT] = ["Fe", "C", "Cu", "Cr", "Ti", "Слит.Fe", "Слит.Cu", "Сталь", "Чипы", "Патр", "Топл", "Шасси", "Оруд"];
pub fn item(v: u8) -> Item { ITEMS[(v as usize) % ITEM_COUNT] }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum B {
    Core = 0, Drill, Smelter, Electronics, Chassis, Armory, Assembly, Research,
    CoalGen, Geothermal, Fusion, Pylon1, Pylon2, Substation, Lamp, Floodlight,
    Turret, Flamer, Bulkhead, Storage, Charger, Siphon, Nest, Router,
}
pub const B_COUNT: usize = 24;
pub const BS: [B; B_COUNT] = [
    B::Core, B::Drill, B::Smelter, B::Electronics, B::Chassis, B::Armory, B::Assembly, B::Research,
    B::CoalGen, B::Geothermal, B::Fusion, B::Pylon1, B::Pylon2, B::Substation, B::Lamp, B::Floodlight,
    B::Turret, B::Flamer, B::Bulkhead, B::Storage, B::Charger, B::Siphon, B::Nest, B::Router,
];
pub fn bkind(v: u8) -> B { BS[(v as usize) % B_COUNT] }

pub struct BDef {
    pub name: &'static str,
    pub size: i32,
    pub hp: f32,
    pub cost: &'static [(Item, u32)],
    /// +генерация кВт, −потребление кВт
    pub power: f32,
    /// (макс. длина пролёта, пропускная способность кВт)
    pub pylon: Option<(f32, f32)>,
    pub light: f32,
    pub tech: Option<(usize, u8)>,
    pub key: &'static str,
    pub desc: &'static str,
    pub buildable: bool,
    /// категория стройменю: 0 бурение, 1 заводы, 2 энергия, 3 оборона, 4 склады, 5 наука
    pub cat: u8,
}

const fn bd(name: &'static str, size: i32, hp: f32, cost: &'static [(Item, u32)], power: f32,
           pylon: Option<(f32, f32)>, light: f32, tech: Option<(usize, u8)>, key: &'static str,
           desc: &'static str, buildable: bool, cat: u8) -> BDef {
    BDef { name, size, hp, cost, power, pylon, light, tech, key, desc, buildable, cat }
}

pub static BDEFS: [BDef; B_COUNT] = [
    bd("Ядро", 3, 2500.0, &[], 80.0, Some((12.0, 300.0)), 18.0, None, "", "Хранилище, штаб и слабый генератор. Потеря — поражение.", false, 0),
    bd("Бур", 1, 160.0, &[(Item::IronIngot, 30)], -10.0, None, 0.0, None, "1", "Ставится на жилу. Добывает руду.", true, 0),
    bd("Плавильня", 2, 300.0, &[(Item::IronIngot, 40)], -30.0, None, 3.0, None, "2", "Руда → слитки, слитки + уголь → сталь.", true, 1),
    bd("Оптико-электронный цех", 2, 280.0, &[(Item::IronIngot, 60), (Item::CopperIngot, 30)], -45.0, None, 2.5, Some((0, 3)), "X", "Медь + кристаллы → микросхемы.", true, 1),
    bd("Цех шасси", 2, 380.0, &[(Item::IronIngot, 60), (Item::Steel, 20)], -55.0, None, 2.5, Some((0, 2)), "Z", "Сталь → гусеничная база.", true, 1),
    bd("Оружейный цех", 2, 320.0, &[(Item::IronIngot, 80)], -50.0, None, 2.0, None, "7", "Слитки + уголь → патроны; сталь + чипы → орудия.", true, 1),
    bd("Сборочный цех", 3, 520.0, &[(Item::IronIngot, 100), (Item::Steel, 30)], -60.0, None, 3.5, None, "0", "Собирает технику из шасси и орудий.", true, 5),
    bd("Исследовательский терминал", 2, 300.0, &[(Item::IronIngot, 100)], -30.0, None, 3.0, None, "9", "Поглощает ресурсы с линий и открывает технологии.", true, 5),
    bd("Угольный генератор", 2, 260.0, &[(Item::IronIngot, 70)], 150.0, None, 3.5, None, "3", "+150 кВт, пока есть уголь.", true, 2),
    bd("Геотермальная станция", 2, 420.0, &[(Item::Steel, 60), (Item::CopperIngot, 40)], 500.0, None, 5.0, Some((1, 3)), "O", "Ставится на лаву. +500 кВт.", true, 2),
    bd("Термоядерный реактор", 3, 700.0, &[(Item::TitaniumOre, 60), (Item::Microchip, 30)], 1500.0, None, 7.0, Some((1, 4)), "P", "+1500 кВт. При взрыве обрушивает свод.", true, 2),
    bd("Малая опора ЛЭП", 1, 90.0, &[(Item::IronIngot, 12)], 0.0, Some((12.0, 300.0)), 0.0, None, "4", "Пролёт 12 тайлов, до 300 кВт.", true, 2),
    bd("Усиленная ЛЭП", 1, 130.0, &[(Item::IronIngot, 20), (Item::CopperIngot, 15)], 0.0, Some((22.0, 800.0)), 0.0, Some((1, 2)), "K", "Пролёт 22 тайла, до 800 кВт, меньше потерь.", true, 2),
    bd("Трансформаторная подстанция", 2, 300.0, &[(Item::Steel, 40), (Item::CopperIngot, 30)], 0.0, Some((12.0, 300.0)), 2.5, Some((1, 3)), "U", "Обнуляет потери в сети и выдаёт врезки врага.", true, 2),
    bd("Настенная лампа", 1, 60.0, &[(Item::IronIngot, 8)], -5.0, None, 14.0, None, "5", "Светит вокруг. Без энергии — тьма.", true, 2),
    bd("Прожектор", 1, 90.0, &[(Item::IronIngot, 25), (Item::CopperIngot, 10)], -20.0, None, 14.0, Some((1, 2)), "J", "Дальний направленный луч. R — поворот.", true, 2),
    bd("Пулемётная турель", 2, 380.0, &[(Item::IronIngot, 60)], -15.0, None, 3.0, None, "6", "Нужны патроны и свет: в темноте не видит цели.", true, 3),
    bd("Огнемётная турель", 2, 420.0, &[(Item::Steel, 40), (Item::IronIngot, 40)], -25.0, None, 3.5, Some((2, 2)), "I", "Выжигает узкие коридоры.", true, 3),
    bd("Гермодверь", 1, 600.0, &[(Item::Steel, 5)], 0.0, None, 0.0, Some((2, 2)), "Y", "Перекрывает туннель.", true, 3),
    bd("Склад", 2, 320.0, &[(Item::IronIngot, 45)], 0.0, None, 0.0, None, "8", "Буфер на 4000 шт: принимает линиями и раздаёт линиями.", true, 4),
    bd("Зарядная станция", 2, 300.0, &[(Item::IronIngot, 60), (Item::CopperIngot, 15)], -40.0, None, 3.0, None, "N", "Заряжает батареи техники и шагоходов.", true, 4),
    bd("Узел-вампир", 1, 150.0, &[(Item::Steel, 20), (Item::Microchip, 10)], -80.0, None, 0.0, Some((2, 3)), "", "Врезка в чужую ЛЭП: высасывает 80 кВт.", false, 0),
    bd("Гнездо тварей", 2, 400.0, &[], 0.0, None, 0.0, None, "", "Слепые пещерные твари.", false, 0),
    bd("Маршрутизатор", 2, 300.0, &[(Item::IronIngot, 15), (Item::CopperIngot, 10)], -8.0, None, 2.0, None, "R", "Разблокирован со старта. Принимает ресурсы с конвейеров и равномерно раздаёт всем подключённым приёмникам (плавильням). Дешёвый узел распределения.", true, 1),
];

pub fn bdef(b: B) -> &'static BDef { &BDEFS[b as usize] }

pub struct Recipe {
    pub inp: &'static [(Item, u32)],
    pub out: &'static [(Item, u32)],
    pub time: f32,
    pub tech: Option<(usize, u8)>,
}
const fn rc(inp: &'static [(Item, u32)], out: &'static [(Item, u32)], time: f32, tech: Option<(usize, u8)>) -> Recipe {
    Recipe { inp, out, time, tech }
}
pub static R_SMELTER: [Recipe; 3] = [
    rc(&[(Item::IronOre, 2)], &[(Item::IronIngot, 1)], 2.2, None),
    rc(&[(Item::CopperOre, 2)], &[(Item::CopperIngot, 1)], 2.2, None),
    rc(&[(Item::IronIngot, 1), (Item::Coal, 1)], &[(Item::Steel, 1)], 3.0, Some((0, 2))),
];
pub static R_ELECTRONICS: [Recipe; 1] = [rc(&[(Item::CopperIngot, 1), (Item::Crystal, 1)], &[(Item::Microchip, 1)], 3.5, None)];
pub static R_CHASSIS: [Recipe; 1] = [rc(&[(Item::Steel, 2)], &[(Item::Chassis, 1)], 5.0, None)];
pub static R_ARMORY: [Recipe; 3] = [
    rc(&[(Item::IronIngot, 1), (Item::Coal, 1)], &[(Item::Ammo, 2)], 2.0, None),
    rc(&[(Item::Steel, 1), (Item::Coal, 1)], &[(Item::Ammo, 4)], 2.0, None),
    rc(&[(Item::Steel, 1), (Item::Microchip, 1)], &[(Item::Gun, 1)], 5.0, Some((2, 2))),
];
pub static R_NONE: [Recipe; 0] = [];
pub fn recipes(b: B) -> &'static [Recipe] {
    match b {
        B::Smelter => &R_SMELTER, B::Electronics => &R_ELECTRONICS, B::Chassis => &R_CHASSIS,
        B::Armory => &R_ARMORY, _ => &R_NONE,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum U { Droid = 0, Buggy, Tank, Walker, Mole, Crawler }
pub const U_COUNT: usize = 6;
pub const US: [U; U_COUNT] = [U::Droid, U::Buggy, U::Tank, U::Walker, U::Mole, U::Crawler];
pub fn ukind(v: u8) -> U { US[(v as usize) % U_COUNT] }

pub struct UDef {
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,      // тайлов/с
    pub dmg: f32,
    pub range: f32,      // тайлы
    pub cd: f32,
    pub vision: f32,
    pub ammo: f32,
    pub fuel: f32,       // запас топлива/заряда
    pub burn: f32,       // расход на тайл пути
    pub cost: &'static [(Item, u32)],
    pub build: f32,
    pub vs_b: f32,       // множитель урона по зданиям
    pub dig: f32,        // время бурения сланца, с (0 — не умеет)
    pub lights: bool,
    pub stealth: bool,
    pub battery: bool,   // заряжается на станции, а не топливом
    pub tech: Option<(usize, u8)>,
    pub desc: &'static str,
}
pub static UDEFS: [UDef; U_COUNT] = [
    UDef { name: "Буровой дроид", hp: 60.0, speed: 3.2, dmg: 0.0, range: 0.0, cd: 1.0, vision: 3.5, ammo: 0.0, fuel: 0.0, burn: 0.0,
           cost: &[(Item::IronIngot, 25)], build: 4.0, vs_b: 0.0, dig: 2.0, lights: false, stealth: false, battery: false, tech: None,
           desc: "Бурит породу по меткам. В темноте вдвое медленнее." },
    UDef { name: "Багги-разведчик", hp: 90.0, speed: 5.5, dmg: 6.0, range: 4.0, cd: 0.35, vision: 7.0, ammo: 60.0, fuel: 100.0, burn: 0.25,
           cost: &[(Item::IronIngot, 3), (Item::Ammo, 2)], build: 8.0, vs_b: 0.6, dig: 0.0, lights: true, stealth: false, battery: true, tech: None,
           desc: "Быстрый, с фарами. Глаза разведки." },
    UDef { name: "Осадный буровой танк", hp: 320.0, speed: 2.6, dmg: 26.0, range: 5.0, cd: 1.0, vision: 5.0, ammo: 24.0, fuel: 120.0, burn: 0.35,
           cost: &[(Item::Chassis, 1), (Item::Gun, 1)], build: 14.0, vs_b: 1.2, dig: 5.0, lights: true, stealth: false, battery: false, tech: Some((2, 2)),
           desc: "Топливо + патроны. Сам пробивает туннели сквозь сланец." },
    UDef { name: "Тяжёлый шагоход", hp: 480.0, speed: 2.0, dmg: 40.0, range: 5.5, cd: 1.3, vision: 5.0, ammo: 30.0, fuel: 150.0, burn: 0.3,
           cost: &[(Item::Chassis, 2), (Item::Gun, 2), (Item::Microchip, 1)], build: 20.0, vs_b: 1.5, dig: 0.0, lights: true, stealth: false, battery: true, tech: Some((2, 4)),
           desc: "Батареи + патроны. Сокрушает укрепления." },
    UDef { name: "Крот-диверсант", hp: 110.0, speed: 3.8, dmg: 10.0, range: 1.5, cd: 0.6, vision: 4.5, ammo: 20.0, fuel: 90.0, burn: 0.15,
           cost: &[(Item::Chassis, 1), (Item::Microchip, 1), (Item::Fuel, 1)], build: 12.0, vs_b: 5.0, dig: 1.2, lights: false, stealth: true, battery: false, tech: Some((2, 3)),
           desc: "Невидимка без фар. Роет лазы, ставит вампиров на ЛЭП и минирует линии." },
    UDef { name: "Пещерная тварь", hp: 110.0, speed: 4.2, dmg: 14.0, range: 1.2, cd: 0.7, vision: 5.5, ammo: 999.0, fuel: 0.0, burn: 0.0,
           cost: &[], build: 0.0, vs_b: 1.0, dig: 0.0, lights: false, stealth: false, battery: false, tech: None,
           desc: "Слепая. Охотится на всех." },
];
pub fn udef(u: U) -> &'static UDef { &UDEFS[u as usize] }

// ── Древо технологий: 3 ветки × 4 уровня ────────────────────────────────────
pub const BRANCH_NAMES: [&str; 3] = ["Горное дело и металлургия", "Энергетика, ЛЭП и свет", "Подземная война"];
pub const TECH_NAMES: [[&str; 4]; 3] = [
    ["Бурение сланца", "Твёрдые породы и сталь", "Кристаллы и кремний", "Титановые сплавы"],
    ["Уголь и малые ЛЭП", "Магистрали и прожекторы", "Геотерма и подстанции", "Термоядерный синтез"],
    ["Пулемёты и багги", "Бронетехника и оборона", "Диверсии и стелс", "Осадные машины"],
];
pub const TECH_DESC: [[&str; 4]; 3] = [
    ["Железо, медь, уголь. Базовые плавильни.", "Алмазные коронки: бурение гранита. Сталь.", "Микросхемы, композитная броня (+30% прочности).", "Сверхпрочные сплавы: +25% урона техники."],
    ["Угольные генераторы, опоры 12 тайлов / 300 кВт.", "Усиленные ЛЭП (22 тайла, 800 кВт), прожекторы, конвейеры Tier 2.", "Геотермальные станции, подстанции (нет потерь, поиск врезок).", "Реактор 1500 кВт."],
    ["Пулемётные турели, багги с фарами.", "Гермодвери, огнемёты, осадные танки, орудия.", "Кроты-диверсанты и узлы-вампиры.", "Тяжёлые шагоходы."],
];
/// Требования для уровней 2..4 каждой ветки
pub static TECH_REQ: [[&[(Item, u32)]; 3]; 3] = [
    [&[(Item::IronIngot, 20), (Item::Coal, 12)], &[(Item::Steel, 15), (Item::Crystal, 10)], &[(Item::Microchip, 12), (Item::TitaniumOre, 10)]],
    [&[(Item::CopperIngot, 15), (Item::Crystal, 8)], &[(Item::Steel, 20), (Item::Microchip, 10)], &[(Item::TitaniumOre, 15), (Item::Fuel, 10)]],
    [&[(Item::Steel, 15), (Item::Ammo, 20)], &[(Item::Microchip, 10), (Item::Fuel, 10)], &[(Item::TitaniumOre, 12), (Item::Ammo, 15)]],
];
pub fn tech_req(branch: usize, cur_level: u8) -> &'static [(Item, u32)] {
    if cur_level >= 4 { &[] } else { TECH_REQ[branch][(cur_level - 1) as usize] }
}
pub fn tech_ok(tech: &[u8; 3], req: Option<(usize, u8)>) -> bool {
    match req { None => true, Some((b, l)) => tech[b] >= l }
}

// ── Прочее ───────────────────────────────────────────────────────────────────
pub const TILE: f32 = 32.0;
pub const MAP_W: i32 = 128;
pub const MAP_H: i32 = 128;
pub const FLOOR: u8 = 0;
pub const SHALE: u8 = 1;
pub const GRANITE: u8 = 2;
pub const OBSIDIAN: u8 = 3;
pub const ORE_IRON: u8 = 1;
pub const ORE_COAL: u8 = 2;
pub const ORE_COPPER: u8 = 3;
pub const ORE_CRYSTAL: u8 = 4;
pub const ORE_TITAN: u8 = 5;
pub const ORE_LAVA: u8 = 6;
pub const ORE_NAMES: [&str; 7] = ["", "Железная жила", "Угольный пласт", "Медная жила", "Кристаллы", "Титановая жила", "Лава"];
pub fn ore_item(o: u8) -> Item {
    match o { ORE_IRON => Item::IronOre, ORE_COAL => Item::Coal, ORE_COPPER => Item::CopperOre, ORE_CRYSTAL => Item::Crystal, _ => Item::TitaniumOre }
}
pub const TEAM_PLAYER: u8 = 0;
pub const TEAM_ENEMY: u8 = 1;
pub const TEAM_NEUTRAL: u8 = 2;

pub const DIG_SHALE: f32 = 2.0;
pub const DIG_GRANITE: f32 = 8.0;
pub const LINE_SPEED: [f32; 2] = [2.0, 3.0]; // тайлов/с по тирам
pub const WIRE_RADIUS: f32 = 4.5;            // радиус локальной кабельной разводки от опоры
pub const SIPHON_KW: f32 = 80.0;
pub const DARK: f32 = 0.12;                  // порог освещённости
