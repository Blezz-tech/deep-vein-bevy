//! Headless-прогон симуляции: проверка правил без графики. `cargo run --release --bin headless -- [секунд]`
use deep_vein_sim::defs::*;
use deep_vein_sim::sim::Sim;
use serde_json::json;

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(600);
    let mut s = Sim::new(1, 1);
    let core = s.core_id(TEAM_PLAYER);
    s.buildings.get_mut(&core).unwrap().inb[Item::IronIngot as usize] = 2000; // тестовый бюджет
    let mut done = [false; 8];
    let ok = |r: Result<u32, String>| if let Err(e) = r { println!("  ! {}", e); };
    println!("start: buildings={} units={}", s.buildings.len(), s.units.len());
    // ── производственная цепочка: буры → плавильня → ядро ──
    let d1 = s.place(TEAM_PLAYER, B::Drill, 21, 110, 0, false).unwrap();
    let d2 = s.place(TEAM_PLAYER, B::Drill, 17, 106, 0, false).unwrap();
    let sm = s.place(TEAM_PLAYER, B::Smelter, 19, 113, 0, false).unwrap();
    let _ = ok(s.add_line(TEAM_PLAYER, vec![d1], sm, 1, false));
    let _ = ok(s.add_line(TEAM_PLAYER, vec![d2], core, 1, false));
    let _ = ok(s.add_line(TEAM_PLAYER, vec![sm], core, 1, false));
    let _ = ok(s.place(TEAM_PLAYER, B::Lamp, 20, 108, 0, false));
    let _ = ok(s.place(TEAM_PLAYER, B::Turret, 12, 106, 0, false));
    let _ = ok(s.place(TEAM_PLAYER, B::Research, 13, 113, 0, false));
    s.set_research(0);
    // ── бурение: зал к северу от каверны ──
    println!("dig: {:?}", s.command(&json!({"t":"dig","x0":18,"y0":99,"x1":26,"y1":101,"on":true})));
    // Приказ копать всем юнитам: список id плоский — вложенный массив парсер
    // команд молча отбросил бы (элемент-массив не число, см. json.rs "order").
    let _ = s.command(&json!({"t":"order","u":s.units.keys().copied().collect::<Vec<_>>(),"k":"dig"}));
    let mut marks = [0u64; 6];
    let mut last = 0.0f32;
    let t0 = std::time::Instant::now();
    while (s.time as u64) < secs && s.over == 0 {
        s.tick();
        let k = (s.time / 60.0) as usize;
        if k < marks.len() && s.time - last >= 60.0 {
            last = s.time;
            marks[k] = s.buildings.values().filter(|b| b.team == TEAM_ENEMY).count() as u64;
        }
        let sec = s.time as u64;
        if sec == 60 && !done[4] { done[4] = true;
            for b in s.buildings.values().filter(|b| b.team == TEAM_PLAYER) {
                println!("  bld {} kind={:?} at {},{} eff={:.2} in={:?} out={:?} want={:?} queue={:?} prog={:.2}", b.id, b.kind, b.tx, b.ty, b.eff, &b.inb[..13], &b.outb[..13], b.want, b.queue, b.prog);
            }
            for l in s.lines.values() { println!("  line {} src={:?} dst={} total={:.1} items={}", l.id, l.srcs, l.dst, l.total, l.items.len()); }
        }
        if sec == 20 && !done[0] { done[0] = true;
            let _ = s.produce(TEAM_PLAYER, core, U::Droid);
            let i = s.save_schematic("Тест".into(), 10, 104, 24, 116).unwrap();
            println!("t=20 schematic #{} items={}", i, s.schematics[i].items.len());
        }
        if sec == 90 && !done[1] { done[1] = true; println!("t=90 place schematic: {:?}", s.command(&json!({"t":"schem_place","i":0,"x":30,"y":70}))); }
        if sec == 200 && !done[2] { done[2] = true;
            let tank = s.spawn(U::Tank, TEAM_PLAYER, 20.5, 100.5);
            let (ex, ey) = s.core_pos(TEAM_ENEMY);
            println!("t=200 tank attack order: {:?}", s.command(&json!({"t":"order","u":[tank],"k":"attack","x":ex,"y":ey})));
        }
        if sec == 240 && !done[3] { done[3] = true;
            println!("t=240 tech={:?} stock={:?} power={:?} stats={:?}", s.tech, &s.buildings[&core].inb[..13], s.pwr[0], s.stats);
            println!("        enemy: blds={} units={} etech={:?} stage={}", s.buildings.values().filter(|b| b.team == TEAM_ENEMY).count(),
                s.units.values().filter(|u| u.team == TEAM_ENEMY).count(), s.etech, s.ai.stage);
        }
    }
    let ms = t0.elapsed().as_millis() as f64 / (secs as f64 * 60.0);
    let snap = s.snapshot();
    println!("END t={:.0}s over={} score={} tick_ms={:.3} phase={}", s.time, s.over, s.score(), ms, s.phase());
    println!("player: blds={} droids={} army={} tech={:?} power={:?}", s.buildings.values().filter(|b| b.team == TEAM_PLAYER).count(), snap["droids"], snap["army"], s.tech, s.pwr[0]);
    if let Some(c) = s.buildings.get(&core) { println!("stock={:?}", &c.inb[..13]); }
    println!("enemy:  blds={} units={} etech={:?} stage={} per_min={:?}", s.buildings.values().filter(|b| b.team == TEAM_ENEMY).count(),
        s.units.values().filter(|u| u.team == TEAM_ENEMY).count(), s.etech, s.ai.stage, marks);
    println!("lines={} units_total={} stats={:?}", s.lines.len(), s.units.len(), s.stats);
    let js = serde_json::to_string(&snap).unwrap();
    println!("snapshot bytes={} units_in_snap={}", js.len(), snap["units"].as_array().map(|a| a.len()).unwrap_or(0));
    assert!(s.buildings.values().filter(|b| b.team == TEAM_ENEMY).count() >= 8, "ИИ должен построить базу");
    assert!(s.stats.made > 20, "производство должно работать");
    assert!(s.tech[0] >= 2, "исследование должно завершиться");
    println!("OK");
}
