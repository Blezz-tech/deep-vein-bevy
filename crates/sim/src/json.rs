//! JSON-мост: снимок состояния для рендера/UI и команды игрока. Используется WASM-оболочкой и Bevy-версией.
use crate::defs::*;
use crate::map::{idx, inside};
use petgraph::visit::EdgeRef;
use crate::sim::{Order, Sim};
use serde_json::{json, Value};

fn r1(v: f32) -> f32 { (v * 10.0).round() / 10.0 }
fn r2(v: f32) -> f32 { (v * 100.0).round() / 100.0 }
fn cost_json(c: &[(Item, u32)]) -> Vec<Value> { c.iter().map(|(i, n)| json!([*i as u8, n])).collect::<Vec<_>>() }

impl Sim {
    pub fn defs_json(&self) -> Value {
        let blds: Vec<Value> = BS.iter().map(|k| {
            let d = bdef(*k);
            json!({"id": *k as u8, "name": d.name, "size": d.size, "hp": d.hp, "cost": cost_json(d.cost), "power": d.power,
                   "pylon": d.pylon.map(|p| json!([p.0, p.1])), "light": d.light, "tech": d.tech.map(|t| json!([t.0, t.1])),
                   "key": d.key, "desc": d.desc, "buildable": d.buildable, "cat": d.cat})
        }).collect();
        let units: Vec<Value> = US.iter().map(|k| {
            let d = udef(*k);
            json!({"id": *k as u8, "name": d.name, "hp": d.hp, "speed": d.speed, "dmg": d.dmg, "range": d.range, "ammo": d.ammo,
                   "fuel": d.fuel, "cost": cost_json(d.cost), "build": d.build, "dig": d.dig, "lights": d.lights,
                   "stealth": d.stealth, "battery": d.battery, "tech": d.tech.map(|t| json!([t.0, t.1])), "desc": d.desc})
        }).collect();
        let tech: Vec<Value> = (0..3).map(|b| json!((0..4).map(|l| json!({
            "name": TECH_NAMES[b][l], "desc": TECH_DESC[b][l], "req": cost_json(tech_req(b, (l + 1) as u8))
        })).collect::<Vec<_>>())).collect();
        json!({"items": ITEM_NAMES, "short": ITEM_SHORT, "buildings": blds, "units": units, "tech": tech,
               "branches": BRANCH_NAMES, "ores": ORE_NAMES, "local": WIRE_RADIUS, "dark": DARK, "w": MAP_W, "h": MAP_H,
               "tile": TILE, "line_speed": LINE_SPEED, "siphon": SIPHON_KW})
    }

    pub fn snapshot(&mut self) -> Value {
        let mut units: Vec<Value> = Vec::new();
        for u in self.units.values() {
            if u.team == TEAM_ENEMY && !self.map.seen_at(u.x, u.y) { continue; }
            let d = udef(u.kind);
            let oc = match u.order { Order::None => 0, Order::Move(..) => 1, Order::Attack(..) => 2, Order::Dig => 3, Order::Siphon(..) => 4, Order::Mine(..) => 5 };
            let flags = (if u.lights { 1 } else { 0 }) | (if u.kind == U::Mole { 2 } else { 0 }) | (if u.has_goal { 4 } else { 0 }) | (if self.map.light_at(u.x, u.y) <= DARK { 8 } else { 0 });
            units.push(json!([u.id, u.kind as u8, u.team, r2(u.x), r2(u.y), r2(u.ang), r1(u.hp), d.hp, r1(u.ammo), r1(u.fuel), flags, oc, u.dig_t.0, u.dig_t.1]));
        }
        let has_sub = self.buildings.values().any(|b| b.team == TEAM_PLAYER && b.kind == B::Substation);
        let mut blds: Vec<Value> = Vec::new();
        let mut siphons: Vec<u32> = Vec::new();
        for b in self.buildings.values() {
            let (cx, cy) = (b.cx(), b.cy());
            if b.team == TEAM_ENEMY {
                if self.map.explored[idx(cx.floor() as i32, cy.floor() as i32)] == 0 { continue; }
                if b.kind == B::Siphon {
                    let seen = has_sub || self.units.values().any(|u| u.team == TEAM_PLAYER && (u.x - cx).powi(2) + (u.y - cy).powi(2) < 20.0);
                    if !seen { continue; }
                    siphons.push(b.id);
                }
            }
            let d = bdef(b.kind);
            let mut ins: Vec<Value> = Vec::new();
            let mut outs: Vec<Value> = Vec::new();
            if b.kind != B::Core {
                for it in 0..ITEM_COUNT {
                    if b.inb[it] > 0 { ins.push(json!(it)); ins.push(json!(b.inb[it])); }
                    if b.outb[it] > 0 { outs.push(json!(it)); outs.push(json!(b.outb[it])); }
                }
            }
            let q: Vec<u8> = b.queue.iter().map(|u| *u as u8).collect();
            blds.push(json!([b.id, b.kind as u8, b.team, b.tx, b.ty, b.dir, r1(b.hp), d.hp, r2(b.eff), b.online as u8, r2(b.prog),
                             r1(b.ammo), r1(b.fuel), ins, outs, q, b.siphon_from, r2(b.age), b.recipe]));
        }
        let mut lines: Vec<Value> = Vec::new();
        for l in self.lines.values() {
            if l.team == TEAM_ENEMY { let p = l.pts[l.pts.len() / 2]; if !self.map.seen_at(p.0, p.1) { continue; } }
            let pts: Vec<f32> = l.pts.iter().flat_map(|p| [r2(p.0), r2(p.1)]).collect();
            let items: Vec<Value> = l.items.iter().map(|(it, off)| json!([*it as u8, r2(*off)])).collect();
            lines.push(json!([l.id, l.team, l.tier, r1(l.hp), l.total, pts, items, l.srcs.first().copied().unwrap_or(0), l.dst]));
        }
        let mut cables: Vec<Value> = Vec::new();
        for e in self.graph.edge_references() {
            let (a, b) = (self.graph[e.source()], self.graph[e.target()]);
            let (Some(ba), Some(bb)) = (self.buildings.get(&a), self.buildings.get(&b)) else { continue };
            if ba.team == TEAM_ENEMY && !self.map.seen_at(ba.cx(), ba.cy()) { continue; }
            if bb.team == TEAM_ENEMY && !self.map.seen_at(bb.cx(), bb.cy()) { continue; }
            let key = if a < b { (a, b) } else { (b, a) };
            let siph = siphons.contains(&a) || siphons.contains(&b);
            cables.push(json!([r2(ba.cx()), r2(ba.cy()), r2(bb.cx()), r2(bb.cy()), r1(e.weight().load), r1(e.weight().cap), e.weight().kind,
                                r2(self.edge_hot.get(&key).copied().unwrap_or(0.0)), siph as u8, a, b]));
        }
        let mut dig: Vec<u32> = Vec::new();
        for i in 0..self.map.dig.len() { if self.map.dig[i] == 1 { dig.push(i as u32); } }
        let core = self.core_id(TEAM_PLAYER);
        let stock: Vec<u32> = self.buildings.get(&core).map(|b| b.inb.to_vec()).unwrap_or_default();
        let ecore = self.core_id(TEAM_ENEMY);
        let (ehp, eknown) = self.buildings.get(&ecore).map(|b| {
            (r1(b.hp), self.map.explored[idx(b.cx().floor() as i32, b.cy().floor() as i32)] == 1)
        }).unwrap_or((0.0, false));
        let research = self.research.map(|br| {
            let lvl = self.tech[br];
            let req = tech_req(br, lvl);
            let mut have = vec![0u32; req.len()];
            let mut term = false;
            for b in self.buildings.values() {
                if b.kind == B::Research && b.team == TEAM_PLAYER { term = true; for (k, (_, n)) in req.iter().enumerate() { have[k] = (have[k] + b.want.get(k).map(|w| w.1).unwrap_or(0)).min(*n); } }
            }
            json!({"b": br, "lvl": lvl, "term": term, "need": req.iter().enumerate().map(|(k, (it, n))| json!([*it as u8, have[k], n])).collect::<Vec<_>>()})
        });
        let mut schems: Vec<Value> = Vec::new();
        for s in self.schematics.iter() {
            let items: Vec<Value> = s.items.iter().map(|(k, dx, dy, dir)| json!([*k as u8, dx, dy, dir])).collect();
            let links: Vec<Value> = s.links.iter().map(|(a, b)| json!([a, b])).collect();
            schems.push(json!({"name": s.name, "w": s.w, "h": s.h, "items": items, "links": links, "cost": cost_json(&s.cost)}));
        }
        let p = self.pwr[TEAM_PLAYER as usize];
        let toasts: Vec<String> = std::mem::take(&mut self.toasts);
        let events: Vec<Value> = std::mem::take(&mut self.events).into_iter().map(|e| json!(e.iter().map(|v| r2(*v)).collect::<Vec<f32>>())).collect();
        let droids = self.units.values().filter(|u| u.team == TEAM_PLAYER && u.kind == U::Droid).count();
        let army = self.units.values().filter(|u| u.team == TEAM_PLAYER && u.kind != U::Droid).count();
        json!({
            "tick": self.tick_n, "time": r1(self.time), "over": self.over, "phase": self.phase(), "diff": self.diff,
            "stock": stock, "power": {"gen": r1(p.gen), "dem": r1(p.dem), "eff": r2(p.eff), "siph": r1(p.siph), "comps": p.comps},
            "tech": self.tech, "research": research, "units": units, "blds": blds, "lines": lines, "cables": cables, "dig": dig,
            "droids": droids, "army": army, "enemy": {"hp": ehp, "known": eknown},
            "stats": {"kills": self.stats.kills, "losses": self.stats.losses, "razed": self.stats.razed, "cut": self.stats.cut, "made": self.stats.made, "waves": self.stats.waves},
            "score": self.score(), "schems": schems, "toasts": toasts, "ev": events,
        })
    }

    pub fn command(&mut self, v: &Value) -> Value {
        let t = v["t"].as_str().unwrap_or("");
        let i32v = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
        let u32v = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
        let f32v = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
        let res: Result<Value, String> = (|| {
            match t {
                "place" => {
                    let id = self.place(TEAM_PLAYER, bkind(v["k"].as_u64().unwrap_or(0) as u8), i32v("x"), i32v("y"), v["d"].as_u64().unwrap_or(0) as u8, false)?;
                    Ok(json!({"id": id}))
                }
                "dig" => {
                    let (x0, y0, x1, y1) = (i32v("x0"), i32v("y0"), i32v("x1"), i32v("y1"));
                    let on = v["on"].as_bool().unwrap_or(true);
                    let (mut n, mut blocked) = (0, 0);
                    for y in y0.min(y1)..=y0.max(y1) { for x in x0.min(x1)..=x0.max(x1) {
                        if !inside(x, y) { continue; }
                        let i = idx(x, y);
                        if on {
                            if self.map.rock[i] == FLOOR { continue; }
                            if self.map.rock[i] == OBSIDIAN { blocked += 1; continue; }
                            if self.map.dig[i] != 1 { self.map.dig[i] = 1; n += 1; }
                        } else if self.map.dig[i] == 1 { self.map.dig[i] = 0; n += 1; }
                    } }
                    Ok(json!({"n": n, "blocked": blocked}))
                }
                "line" => {
                    let srcs: Vec<u32> = v["s"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default();
                    let tier = v["tier"].as_u64().unwrap_or(1) as u8;
                    let id = self.add_line(TEAM_PLAYER, srcs, u32v("d"), tier, false)?;
                    Ok(json!({"id": id}))
                }
                "demolish" => { self.demolish(TEAM_PLAYER, u32v("id"))?; Ok(json!({})) }
                "line_del" => { self.del_line(TEAM_PLAYER, u32v("id"))?; Ok(json!({})) }
                "order" => {
                    let ids: Vec<u32> = v["u"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default();
                    let k = v["k"].as_str().unwrap_or("");
                    let (x, y, target) = (f32v("x"), f32v("y"), u32v("id"));
                    let mut n = 0;
                    for id in ids {
                        let Some(u) = self.units.get_mut(&id) else { continue };
                        if u.team != TEAM_PLAYER { continue; }
                        match k {
                            "move" => { u.order = Order::Move(x, y); u.bore = false; u.has_goal = false; u.path.clear(); u.repath = 0.0; }
                            "attack" | "bore" => { u.order = Order::Attack(x, y); u.bore = udef(u.kind).dig > 0.0; u.has_goal = false; u.path.clear(); u.repath = 0.0; }
                            "stop" => { u.order = Order::None; u.has_goal = false; u.path.clear(); u.tgt_u = 0; u.tgt_b = 0; u.tgt_l = 0; u.dig_t = (0, 0); }
                            "lights" => { if udef(u.kind).lights { u.lights = !u.lights; } }
                            "dig" => { u.order = Order::Dig; u.has_goal = false; u.path.clear(); }
                            "siphon" => { u.order = Order::Siphon(target); u.bore = true; u.has_goal = false; u.path.clear(); u.repath = 0.0; }
                            "mine" => { u.order = Order::Mine(target); u.bore = true; u.has_goal = false; u.path.clear(); u.repath = 0.0; }
                            _ => {}
                        }
                        n += 1;
                    }
                    Ok(json!({"n": n}))
                }
                "produce" => { self.produce(TEAM_PLAYER, u32v("id"), ukind(v["u"].as_u64().unwrap_or(0) as u8))?; Ok(json!({})) }
                "research" => { self.set_research(v["b"].as_u64().unwrap_or(0) as usize); Ok(json!({})) }
                "schem_save" => {
                    let i = self.save_schematic(v["name"].as_str().unwrap_or("Схема").to_string(), i32v("x0"), i32v("y0"), i32v("x1"), i32v("y1"))?;
                    Ok(json!({"i": i}))
                }
                "schem_place" => { let n = self.place_schematic(v["i"].as_u64().unwrap_or(0) as usize, i32v("x"), i32v("y"))?; Ok(json!({"n": n})) }
                "schem_del" => { let i = v["i"].as_u64().unwrap_or(0) as usize; if i < self.schematics.len() { self.schematics.remove(i); } Ok(json!({})) }
                _ => Err("Неизвестная команда".into()),
            }
        })();
        match res { Ok(d) => json!({"ok": true, "d": d}), Err(e) => json!({"ok": false, "e": e}) }
    }
}
