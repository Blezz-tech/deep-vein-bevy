#[cfg(test)]
mod tests {
    use crate::model::*;
    use bevy::prelude::Vec2;

    fn started_game() -> Game {
        let mut g = Game::new(12345);
        g.started = true;
        g.compute_lighting();
        g
    }

    #[test]
    fn map_has_core_and_starting_ores() {
        let g = started_game();
        assert!(g.buildings.iter().any(|b| b.kind == BKind::Core));
        assert_eq!(g.drones.len(), 3);
        for (x, y, ore) in [(8,34,Ore::Iron),(8,38,Ore::Coal),(15,33,Ore::Copper),(15,39,Ore::Iron),(17,36,Ore::Coal)] {
            let t = g.tile(x, y).unwrap();
            assert_eq!(t.ore, ore);
            assert_eq!(t.terrain, Terrain::Floor);
        }
        assert!(g.tiles.iter().any(|t| t.explored));
    }

    #[test]
    fn mining_and_conveyor_feed_core() {
        let mut g = started_game();
        let miner = g.add_building(BKind::Miner, 8, 34, true).unwrap();
        let core = g.buildings.iter().find(|b| b.kind == BKind::Core).unwrap().id;
        assert!(g.create_links(&[miner], core).is_ok());
        let before = g.stock.get(ResKind::Iron);
        for _ in 0..300 { g.update(1.0 / 30.0); }
        assert!(g.stock.get(ResKind::Iron) > before, "iron did not arrive: {} -> {}", before, g.stock.get(ResKind::Iron));
        assert!(g.links[0].items.len() > 0 || g.stats_delivered > 0.0);
    }

    #[test]
    fn power_and_research_work() {
        let mut g = started_game();
        let research = g.add_building(BKind::Research, 13, 36, true).unwrap();
        g.recompute_power();
        assert!(g.building(research).map(|b| b.powered).unwrap_or(false));
        g.start_research(Tech::Mining2).unwrap();
        for _ in 0..1000 { g.update(0.05); }
        assert!(g.has_tech(Tech::Mining2));
        assert!(g.has_tech(Tech::Power2) == false);
    }

    #[test]
    fn granite_needs_tech_and_obsidian_is_indestructible() {
        let mut g = started_game();
        let granite = Game::idx(5, 5);
        g.tiles[granite].terrain = Terrain::Rock;
        g.tiles[granite].hard = 2;
        g.tiles[granite].explored = true;
        assert!(g.designate_mine(5, 5, 5, 5).is_err());
        g.research_done[Tech::Mining2.index()] = true;
        assert!(g.designate_mine(5, 5, 5, 5).is_ok());
        let obsidian = Game::idx(6, 5);
        g.tiles[obsidian].terrain = Terrain::Rock;
        g.tiles[obsidian].hard = 3;
        g.tiles[obsidian].explored = true;
        assert!(g.designate_mine(6, 5, 6, 5).is_err());
    }

    #[test]
    fn units_can_attack_and_win() {
        let mut g = started_game();
        g.produce_unit(false).unwrap();
        assert_eq!(g.units.len(), 1);
        let id = g.units[0].id;
        g.units[0].selected = true;
        g.units[0].pos = Vec2::new(g.enemy_core.0 as f32 - 2.0, g.enemy_core.1 as f32);
        g.tiles[Game::idx(g.enemy_core.0 - 2, g.enemy_core.1)].explored = true;
        for _ in 0..2000 {
            g.update(0.05);
            if g.status == GameStatus::Won { break; }
        }
        assert_eq!(g.status, GameStatus::Won);
        assert!(g.units.iter().any(|u| u.id == id));
    }

    #[test]
    fn pathfinding_rejects_out_of_bounds_without_panicking() {
        let g = started_game();
        for point in [(-1, 0), (MW, MH), (i32::MAX, i32::MIN)] {
            assert!(g.find_path(point, (12, 36), false).is_none());
            assert!(g.find_path((12, 36), point, false).is_none());
            assert!(g.find_path(point, point, false).is_none());
        }
    }

    #[test]
    fn free_placement_still_checks_bounds_and_occupancy() {
        let mut g = started_game();
        let before = g.buildings.len();
        assert!(g.add_building(BKind::Miner, -1, 0, true).is_err());
        assert!(g.add_building(BKind::Pole, MW, MH, true).is_err());
        assert!(g.add_building(BKind::Pole, 12, 36, true).is_err());
        assert_eq!(g.buildings.len(), before);
    }

    #[test]
    fn oversized_mining_selection_is_safe() {
        let mut g = started_game();
        assert!(g.designate_mine(i32::MIN, i32::MIN, i32::MAX, i32::MAX).is_err());
        assert!(g.designate_mine(0, 0, 26, 1).is_err());
        assert!(g.designations.is_empty());
    }

    #[test]
    fn duplicate_sources_do_not_charge_twice() {
        let mut single = started_game();
        let mut duplicate = started_game();
        for g in [&mut single, &mut duplicate] {
            g.add_building(BKind::Miner, 8, 34, true).unwrap();
        }
        let src = single.building_at(8, 34).unwrap().id;
        let dst = single.building_at(12, 36).unwrap().id;
        assert_eq!(single.create_links(&[src], dst).unwrap(), 1);
        assert_eq!(duplicate.create_links(&[src, src], dst).unwrap(), 1);
        assert_eq!(single.stock.get(ResKind::Iron), duplicate.stock.get(ResKind::Iron));
        assert_eq!(duplicate.links.len(), 1);
    }

    #[test]
    fn disabled_factory_preserves_paid_recipe() {
        let mut g = started_game();
        let id = g.add_building(BKind::Smelter, 13, 36, true).unwrap();
        let b = g.building_mut(id).unwrap();
        b.working = true;
        b.progress = 2.0;
        b.enabled = false;
        g.update(0.05);
        let b = g.building(id).unwrap();
        assert!(b.working);
        assert_eq!(b.progress, 2.0);
        g.building_mut(id).unwrap().enabled = true;
        g.recompute_power();
        for _ in 0..60 { g.update(0.05); }
        assert_eq!(g.building(id).unwrap().output[ResKind::Steel.index()], 1.0);
    }

    #[test]
    fn invalid_delta_and_pause_do_not_advance_time() {
        let mut g = started_game();
        for dt in [f32::NAN, f32::INFINITY, -1.0, 0.0] { g.update(dt); }
        assert_eq!(g.time, 0.0);
        g.paused = true;
        g.update(0.05);
        assert_eq!(g.time, 0.0);
    }
}
