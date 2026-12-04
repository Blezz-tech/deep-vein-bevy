//! Юниты: спавн, движение, мышление, бурение, вскрытие тайлов.
use super::*;
use crate::defs::*;
use crate::map::{idx, inside};
use std::collections::{BTreeMap};

impl Sim {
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

    pub(crate) fn free_spot_at(&self, cx: f32, cy: f32, r0: f32) -> (f32, f32) {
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

    pub(crate) fn free_spot(&self, team: u8, r: f32) -> (f32, f32) { let (x, y) = self.core_pos(team); self.free_spot_at(x, y, r) }

    pub(crate) fn hurt_unit(&mut self, id: u32, dmg: f32, by: u8) {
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

    pub(crate) fn units_tick(&mut self, dt: f32) {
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

    pub(crate) fn step_unit(&mut self, u: &mut Unit, dt: f32) {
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

    pub(crate) fn move_unit(&mut self, u: &mut Unit, dt: f32) {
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

    pub(crate) fn think_unit(&mut self, u: &mut Unit) {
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

    pub(crate) fn think_droid(&mut self, u: &mut Unit) {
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
}
