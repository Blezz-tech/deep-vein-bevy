//! Урон и разрушения: здания, взрывы, обрушение свода.
use super::*;
use crate::defs::*;
use crate::map::{idx, inside};

impl Sim {
    pub(crate) fn cave_in(&mut self, cx: f32, cy: f32) {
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

    pub(crate) fn hurt_building(&mut self, id: u32, dmg: f32, by: u8) {
        let dead = match self.buildings.get_mut(&id) { Some(b) if !b.dead => { b.hp -= dmg; b.hp <= 0.0 } _ => false };
        if dead { self.remove_building(id, true, by); }
    }

    pub(crate) fn explode(&mut self, x: f32, y: f32, r: f32, dmg: f32, by: u8) {
        self.events.push(vec![1.0, x, y, r]);
        self.flashes.push((x, y, r * 1.6, 0.35));
        let ids: Vec<u32> = self.units.values().filter(|u| !u.dead && (u.x - x).powi(2) + (u.y - y).powi(2) < r * r).map(|u| u.id).collect();
        for id in ids { self.hurt_unit(id, dmg, by); }
        let ids: Vec<u32> = self.buildings.values().filter(|b| !b.dead && (b.cx() - x).powi(2) + (b.cy() - y).powi(2) < (r + b.size as f32 * 0.5).powi(2)).map(|b| b.id).collect();
        for id in ids { self.hurt_building(id, dmg, by); }
        let ids: Vec<u32> = self.lines.values().filter(|l| l.pts.iter().any(|p| (p.0 - x).powi(2) + (p.1 - y).powi(2) < r * r)).map(|l| l.id).collect();
        for id in ids { self.hurt_line(id, dmg, by); }
    }
}
