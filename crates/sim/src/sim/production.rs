//! Производство, рецепты, потребности зданий, турели, очередь юнитов и исследования.
use super::*;
use crate::map::{idx};

impl Sim {
    pub(crate) fn step_building(&mut self, b: &mut Building, dt: f32) {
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
            B::Router => {
                // Маршрутизатор: забирает ресурсы из входного буфера и равномерно
                // выставляет их в выходной буфер, откуда конвейеры забирают их
                // к подключённым потребителям.
                for it in 0..ITEM_COUNT {
                    let have = b.inb[it];
                    if have == 0 { continue; }
                    let mv = have.min(2);
                    b.inb[it] -= mv;
                    if b.outb[it] < 12 { b.outb[it] += mv; }
                }
            }
            _ => {}
        }
        let _ = d;
    }

    pub(crate) fn wants(&self, b: &Building) -> Vec<Item> {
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
            B::Router => { v = ITEMS.to_vec(); }
            _ => { let tech = self.tech_of(b.team); for r in recipes(b.kind) { if tech_ok(&tech, r.tech) { for (it, _) in r.inp { if !v.contains(it) { v.push(*it); } } } } }
        }
        v
    }
    #[allow(dead_code)]

    #[allow(dead_code)]
    pub(crate) fn accepts(&self, b: &Building, it: Item) -> bool {
        match b.kind { B::Core | B::Storage | B::Router => true, _ => self.wants(b).contains(&it) }
    }

    pub(crate) fn turret_step(&mut self, b: &mut Building, dt: f32) {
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

}
