//! Схемы (blueprints): сохранение и развёртывание.
use super::*;
use crate::defs::*;
use std::collections::{BTreeMap};

impl Sim {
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

}
