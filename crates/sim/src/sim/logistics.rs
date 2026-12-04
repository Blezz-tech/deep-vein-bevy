//! Свободные конвейеры: прокладка, движение груза, раздача хабов, снабжение юнитов.
use super::*;
use crate::map::smooth;

impl Sim {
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

    /// Снос своей линии. Груз в пути теряется (как содержимое блока в Mindustry).
    pub fn del_line(&mut self, team: u8, id: u32) -> Result<(), String> {
        let Some(l) = self.lines.get(&id) else { return Err("Нет линии".into()) };
        if l.team != team { return Err("Чужая линия".into()); }
        self.remove_line(id, false);
        Ok(())
    }

    pub(crate) fn remove_line(&mut self, id: u32, violent: bool) {
        if let Some(l) = self.lines.remove(&id) {
            if violent {
                let p = l.pts[l.pts.len() / 2];
                self.events.push(vec![1.0, p.0, p.1, 1.0]);
                if l.team == TEAM_ENEMY { self.stats.cut += 1; }
                else { self.toasts.push("Конвейерная линия перерезана!".into()); }
            }
        }
    }

    pub(crate) fn hurt_line(&mut self, id: u32, dmg: f32, by: u8) {
        let dead = match self.lines.get_mut(&id) { Some(l) => { l.hp -= dmg; l.hp <= 0.0 } None => false };
        if dead { self.remove_line(id, true); }
        let _ = by;
    }

    pub(crate) fn lines_tick(&mut self, dt: f32) {
        let ids: Vec<u32> = self.lines.keys().copied().collect();
        for id in ids {
            let Some(mut l) = self.lines.remove(&id) else { continue };
            let sp = LINE_SPEED[(l.tier - 1) as usize];
            // Что готов принять получатель: грузим только нужное, иначе конец линии встанет.
            // Маршрутизатор принимает всё, чтобы равномерно перераспределить дальше.
            let wants: Option<Vec<Item>> = self.buildings.get(&l.dst).map(|b| if matches!(b.kind, B::Core | B::Storage | B::Router) { ITEMS.to_vec() } else { self.wants(b) });
            for s in l.srcs.clone().iter() {
                let Some(b) = self.buildings.get_mut(s) else { continue };
                if b.dead { continue; }
                // Маршрутизатор тоже может раздавать свой накопленный склад по линиям.
                let hub = matches!(b.kind, B::Core | B::Storage | B::Router);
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


    pub(crate) fn resupply(&mut self) {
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

}
