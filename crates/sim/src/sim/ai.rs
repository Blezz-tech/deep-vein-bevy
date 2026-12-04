//! ИИ врага: стройка базы, разводка линий, производство волн, диверсии.
use super::*;
use crate::defs::*;
use crate::map::{idx, inside};

impl Sim {
    // ═══ ИИ ВРАГА ══════════════════════════════════════════════════════════════
    pub(crate) fn force_place(&mut self, kind: B, tx: i32, ty: i32) -> Option<u32> {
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

    /// ИИ ставит бур на первую свободную жилу (уголь — в первую очередь) и сразу тянет линии.
    pub(crate) fn ai_add_drill(&mut self) -> bool {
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

    pub(crate) fn ai_step(&mut self) {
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

}
