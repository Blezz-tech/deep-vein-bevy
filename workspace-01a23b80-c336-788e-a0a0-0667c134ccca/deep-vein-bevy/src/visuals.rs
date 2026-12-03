use bevy::prelude::*;
use std::collections::HashMap;
use crate::model::*;
use crate::textures::{build_textures, GameTextures};
use crate::{UiMode, UiState};

#[derive(Component)] pub struct TileVisual { pub x: i32, pub y: i32 }
#[derive(Component)] pub struct OreVisual { pub x: i32, pub y: i32 }
#[derive(Component)] pub struct BuildingVisual(pub u32);
#[derive(Component)] pub struct UnitVisual(pub u32);
#[derive(Component)] pub struct EnemyVisual(pub u32);
#[derive(Component)] pub struct DroneVisual(pub usize);
#[derive(Component)] pub struct GlowVisual(pub u32);

#[derive(Resource, Default)]
pub struct Visuals {
    pub buildings: HashMap<u32, Entity>,
    pub glows: HashMap<u32, Entity>,
    pub units: HashMap<u32, Entity>,
    pub enemies: HashMap<u32, Entity>,
    pub drones: HashMap<usize, Entity>,
    pub nests: HashMap<u32, Entity>,
    pub enemy_core: Option<Entity>,
}

fn v2(x: i32, y: i32) -> Vec2 { Vec2::new(x as f32 * TILE, y as f32 * TILE) }
fn world(p: Vec2) -> Vec2 { p * TILE }

pub fn setup_world(mut commands: Commands, game: Res<Game>, mut images: ResMut<Assets<Image>>, mut visuals: ResMut<Visuals>) {
    let textures = build_textures(&mut images);
    for y in 0..MH {
        for x in 0..MW {
            let t = game.tile(x, y).unwrap();
            let idx = terrain_index(t.terrain) * 4 + t.variant as usize;
            commands.spawn((
                SpriteBundle {
                    texture: textures.tiles[idx].clone(),
                    sprite: Sprite { custom_size: Some(Vec2::splat(TILE + 0.7)), ..default() },
                    transform: Transform::from_translation(v2(x, y).extend(0.0)),
                    ..default()
                },
                TileVisual { x, y },
            ));
            if t.ore != Ore::None {
                commands.spawn((
                    SpriteBundle {
                        texture: textures.ores[t.ore.index() as usize].clone(),
                        sprite: Sprite { custom_size: Some(Vec2::splat(TILE)), ..default() },
                        transform: Transform::from_translation(v2(x, y).extend(1.0)),
                        ..default()
                    },
                    OreVisual { x, y },
                ));
            }
        }
    }
    let core_entity = commands.spawn((
        SpriteBundle {
            texture: textures.enemy_core.clone(),
            sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 2.0)), ..default() },
            transform: Transform::from_translation(v2(game.enemy_core.0, game.enemy_core.1).extend(9.0)),
            visibility: Visibility::Hidden,
            ..default()
        },
        Name::new("Enemy Core"),
    )).id();
    visuals.enemy_core = Some(core_entity);
    for nest in &game.nests {
        let e = commands.spawn((
            SpriteBundle {
                texture: textures.nest.clone(),
                sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 1.1)), ..default() },
                transform: Transform::from_translation(v2(nest.x, nest.y).extend(6.0)),
                visibility: Visibility::Hidden,
                ..default()
            },
            Name::new("Creature Nest"),
        )).id();
        visuals.nests.insert(nest.id, e);
    }
    commands.insert_resource(textures);
}

fn terrain_index(t: Terrain) -> usize { match t { Terrain::Rock => 0, Terrain::Floor => 3, Terrain::Lava => 4 } }
fn rock_index(t: &Tile) -> usize {
    if t.terrain == Terrain::Rock { match t.hard { 2 => 1, 3 => 2, _ => 0 } } else { terrain_index(t.terrain) }
}
fn light_at(game: &Game, x: i32, y: i32) -> f32 {
    if !Game::inside(x, y) { return 0.0; }
    let i = Game::idx(x, y);
    if !game.tiles[i].explored { return 0.0; }
    0.2 + game.light[i].clamp(0.0, 1.0) * 0.8
}
fn tint(b: f32) -> Color { Color::srgb(b, b, b) }

pub fn sync_terrain(
    game: Res<Game>,
    textures: Res<GameTextures>,
    tiles: Query<(Entity, &TileVisual)>,
    ores: Query<(Entity, &OreVisual)>,
    mut sprites: Query<&mut Sprite>,
    mut handles: Query<&mut Handle<Image>>,
    mut timer: Local<f32>,
    time: Res<Time>,
) {
    *timer -= time.delta_seconds();
    if *timer > 0.0 { return; }
    *timer = 0.08;
    for (entity, tv) in tiles.iter() {
        let Ok(mut sprite) = sprites.get_mut(entity) else { continue };
        let t = game.tile(tv.x, tv.y).unwrap();
        let idx = rock_index(t) * 4 + t.variant as usize;
        if let Ok(mut handle) = handles.get_mut(entity) { if *handle != textures.tiles[idx] { *handle = textures.tiles[idx].clone(); } }
        let b = if t.explored { light_at(&game, tv.x, tv.y) } else { 0.36 };
        let _ = &textures;
        sprite.color = if t.terrain == Terrain::Lava && t.explored {
            Color::srgb(0.9 + (game.time * 2.0 + tv.x as f32).sin() * 0.1, 0.58, 0.42)
        } else { tint(b) };
    }
    for (entity, ov) in ores.iter() {
        let Ok(mut sprite) = sprites.get_mut(entity) else { continue };
        let t = game.tile(ov.x, ov.y).unwrap();
        let visible = t.ore != Ore::None && t.explored;
        sprite.color = tint((0.3 + light_at(&game, ov.x, ov.y) * 1.4).min(1.0));
        if t.ore != Ore::None { if let Ok(mut handle) = handles.get_mut(entity) { *handle = textures.ores[t.ore.index() as usize].clone(); } }
        sprite.color.set_alpha(if visible { 1.0 } else { 0.0 });
    }
}

pub fn sync_structures(
    mut commands: Commands,
    game: Res<Game>,
    textures: Res<GameTextures>,
    mut visuals: ResMut<Visuals>,
    existing_buildings: Query<(Entity, &BuildingVisual)>,
    mut sprites: Query<&mut Sprite>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
) {
    let live: std::collections::HashSet<u32> = game.buildings.iter().map(|b| b.id).collect();
    for (entity, bv) in existing_buildings.iter() {
        if !live.contains(&bv.0) {
            commands.entity(entity).despawn_recursive();
            visuals.buildings.remove(&bv.0);
            if let Some(glow) = visuals.glows.remove(&bv.0) { commands.entity(glow).despawn_recursive(); }
        }
    }
    for b in &game.buildings {
        let pos = world(b.pos()).extend(10.0 + b.y as f32 * 0.001);
        if !visuals.buildings.contains_key(&b.id) {
            let e = commands.spawn((
                SpriteBundle {
                    texture: textures.buildings[&b.kind].clone(),
                    sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 1.18)), ..default() },
                    transform: Transform::from_translation(pos),
                    ..default()
                },
                BuildingVisual(b.id),
            )).id();
            visuals.buildings.insert(b.id, e);
        }
        let is_light = matches!(b.kind, BKind::Core | BKind::Lamp | BKind::Smelter | BKind::Geothermal);
        if is_light && !visuals.glows.contains_key(&b.id) {
            let e = commands.spawn((
                SpriteBundle {
                    texture: textures.glow.clone(),
                    sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 7.0)), color: Color::srgba(1.0, 0.65, 0.25, 0.25), ..default() },
                    transform: Transform::from_translation(world(b.pos()).extend(20.0)),
                    ..default()
                },
                GlowVisual(b.id),
            )).id();
            visuals.glows.insert(b.id, e);
        }
        if let Some(&entity) = visuals.buildings.get(&b.id) {
            if let Ok(mut sprite) = sprites.get_mut(entity) {
                sprite.color = tint(light_at(&game, b.x, b.y).max(0.2));
            }
            if let Ok(mut transform) = transforms.get_mut(entity) {
                transform.translation = pos;
                transform.rotation = if b.kind == BKind::Turret { Quat::from_rotation_z(b.angle) } else { Quat::IDENTITY };
            }
            if let Ok(mut vis) = visibilities.get_mut(entity) { *vis = Visibility::Inherited; }
        }
        if let Some(&entity) = visuals.glows.get(&b.id) {
            let active = match b.kind {
                BKind::Core => true,
                BKind::Lamp => b.powered,
                BKind::Smelter => b.active,
                BKind::Geothermal => true,
                _ => false,
            };
            if let Ok(mut vis) = visibilities.get_mut(entity) { *vis = if active { Visibility::Inherited } else { Visibility::Hidden }; }
            if let Ok(mut transform) = transforms.get_mut(entity) { transform.translation = world(b.pos()).extend(20.0); }
            if let Ok(mut sprite) = sprites.get_mut(entity) {
                let size = match b.kind { BKind::Core => 6.4, BKind::Lamp => 5.4, _ => 4.0 };
                sprite.custom_size = Some(Vec2::splat(TILE * size));
                sprite.color = match b.kind {
                    BKind::Core => Color::srgba(1.0, 0.55, 0.16, 0.22),
                    BKind::Lamp => Color::srgba(1.0, 0.77, 0.38, 0.25 * b.power_factor),
                    BKind::Geothermal => Color::srgba(1.0, 0.3, 0.08, 0.28),
                    _ => Color::srgba(1.0, 0.35, 0.08, 0.24),
                };
            }
        }
    }
    for nest in &game.nests {
        if let Some(&entity) = visuals.nests.get(&nest.id) {
            let explored = game.tile(nest.x, nest.y).map(|t| t.explored).unwrap_or(false);
            if let Ok(mut vis) = visibilities.get_mut(entity) { *vis = if explored { Visibility::Inherited } else { Visibility::Hidden }; }
            if let Ok(mut sprite) = sprites.get_mut(entity) { sprite.color = if nest.active { Color::srgb(0.85, 0.42, 0.34) } else { tint(0.55) }; }
        }
    }
    if let Some(entity) = visuals.enemy_core {
        let explored = game.tile(game.enemy_core.0, game.enemy_core.1).map(|t| t.explored).unwrap_or(false);
        if let Ok(mut vis) = visibilities.get_mut(entity) { *vis = if explored { Visibility::Inherited } else { Visibility::Hidden }; }
        if let Ok(mut sprite) = sprites.get_mut(entity) { sprite.color = tint(light_at(&game, game.enemy_core.0, game.enemy_core.1).max(0.2)); }
        if let Ok(mut transform) = transforms.get_mut(entity) { transform.scale = Vec3::splat(1.0 + (game.time * 2.0).sin() * 0.035); }
    }
}

pub fn sync_actors(
    mut commands: Commands,
    game: Res<Game>,
    textures: Res<GameTextures>,
    mut visuals: ResMut<Visuals>,
    existing_units: Query<(Entity, &UnitVisual)>,
    existing_enemies: Query<(Entity, &EnemyVisual)>,
    existing_drones: Query<(Entity, &DroneVisual)>,
    mut sprites: Query<&mut Sprite>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
) {
    let live_units: std::collections::HashSet<u32> = game.units.iter().map(|u| u.id).collect();
    for (entity, uv) in existing_units.iter() { if !live_units.contains(&uv.0) { commands.entity(entity).despawn_recursive(); visuals.units.remove(&uv.0); } }
    for u in &game.units {
        if !visuals.units.contains_key(&u.id) {
            let e = commands.spawn((
                SpriteBundle {
                    texture: if u.kind == 1 { textures.mech.clone() } else { textures.scout.clone() },
                    sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 0.95)), ..default() },
                    transform: Transform::from_translation(world(u.pos).extend(15.0)),
                    ..default()
                },
                UnitVisual(u.id),
            )).id();
            visuals.units.insert(u.id, e);
        }
        if let Some(&entity) = visuals.units.get(&u.id) {
            if let Ok(mut sprite) = sprites.get_mut(entity) { sprite.color = tint(light_at(&game, u.pos.x.round() as i32, u.pos.y.round() as i32).max(0.25)); }
            if let Ok(mut transform) = transforms.get_mut(entity) { transform.translation = world(u.pos).extend(15.0); transform.rotation = Quat::from_rotation_z(u.angle); }
        }
    }
    let live_enemies: std::collections::HashSet<u32> = game.enemies.iter().map(|e| e.id).collect();
    for (entity, ev) in existing_enemies.iter() { if !live_enemies.contains(&ev.0) { commands.entity(entity).despawn_recursive(); visuals.enemies.remove(&ev.0); } }
    for e in &game.enemies {
        if !visuals.enemies.contains_key(&e.id) {
            let ent = commands.spawn((
                SpriteBundle {
                    texture: if e.kind == 1 { textures.brute.clone() } else { textures.crawler.clone() },
                    sprite: Sprite { custom_size: Some(Vec2::splat(TILE * if e.kind == 1 { 1.25 } else { 0.95 })), ..default() },
                    transform: Transform::from_translation(world(e.pos).extend(14.0)),
                    ..default()
                },
                EnemyVisual(e.id),
            )).id();
            visuals.enemies.insert(e.id, ent);
        }
        if let Some(&entity) = visuals.enemies.get(&e.id) {
            let b = light_at(&game, e.pos.x.round() as i32, e.pos.y.round() as i32);
            if let Ok(mut vis) = visibilities.get_mut(entity) { *vis = if b > 0.15 { Visibility::Inherited } else { Visibility::Hidden }; }
            if let Ok(mut sprite) = sprites.get_mut(entity) { sprite.color = tint(b.max(0.15)); }
            if let Ok(mut transform) = transforms.get_mut(entity) { transform.translation = world(e.pos).extend(14.0); transform.rotation = Quat::from_rotation_z(e.angle); }
        }
    }
    let live_drones: std::collections::HashSet<usize> = game.drones.iter().map(|d| d.id).collect();
    for (entity, dv) in existing_drones.iter() { if !live_drones.contains(&dv.0) { commands.entity(entity).despawn_recursive(); visuals.drones.remove(&dv.0); } }
    for drone in &game.drones {
        if !visuals.drones.contains_key(&drone.id) {
            let ent = commands.spawn((
                SpriteBundle { texture: textures.drone.clone(), sprite: Sprite { custom_size: Some(Vec2::splat(TILE * 0.65)), ..default() }, transform: Transform::from_translation(world(drone.pos).extend(16.0)), ..default() },
                DroneVisual(drone.id),
            )).id();
            visuals.drones.insert(drone.id, ent);
        }
        if let Some(&entity) = visuals.drones.get(&drone.id) {
            if let Ok(mut sprite) = sprites.get_mut(entity) { sprite.color = tint(light_at(&game, drone.pos.x.round() as i32, drone.pos.y.round() as i32).max(0.25)); }
            if let Ok(mut transform) = transforms.get_mut(entity) { transform.translation = world(drone.pos).extend(16.0); transform.rotation = Quat::from_rotation_z(drone.angle); }
        }
    }
}

fn rect_gizmo(gizmos: &mut Gizmos, center: Vec2, size: Vec2, color: Color) {
    let h = size / 2.0;
    gizmos.linestrip_2d([center + Vec2::new(-h.x, -h.y), center + Vec2::new(h.x, -h.y), center + Vec2::new(h.x, h.y), center + Vec2::new(-h.x, h.y), center + Vec2::new(-h.x, -h.y)], color);
}
fn path_point(path: &[Vec2], d: f32) -> Vec2 {
    let mut left = d;
    for w in path.windows(2) { let len = w[0].distance(w[1]); if left <= len && len > 0.0 { return w[0].lerp(w[1], (left / len).clamp(0.0, 1.0)); } left -= len; }
    *path.last().unwrap_or(&Vec2::ZERO)
}

pub fn draw_gizmos(mut gizmos: Gizmos, game: Res<Game>, ui: Res<UiState>, time: Res<Time>) {
    let amber = Color::srgb(0.95, 0.62, 0.2);
    for r in &game.designations {
        gizmos.rect_2d(v2(r.x, r.y), 0.0, Vec2::splat(TILE - 3.0), Color::srgba(0.9, 0.6, 0.16, 0.16));
    }
    for l in &game.links {
        if l.path.len() < 2 { continue; }
        let points: Vec<Vec2> = l.path.iter().map(|p| world(*p)).collect();
        gizmos.linestrip_2d(points.clone(), Color::srgb(0.12, 0.13, 0.12));
        gizmos.linestrip_2d(points.clone(), if l.tier == 2 { Color::srgb(0.3, 0.55, 0.58) } else { Color::srgb(0.48, 0.37, 0.2) });
        for packet in &l.items { gizmos.circle_2d(world(path_point(&l.path, packet.d)), 4.0, Color::srgb(0.95, 0.75, 0.35)); }
        if let Some(p) = l.path.first() { rect_gizmo(&mut gizmos, world(*p), Vec2::splat(10.0), amber); }
    }
    for edge in &game.local_edges { gizmos.line_2d(world(edge.a), world(edge.b), Color::srgba(0.32, 0.39, 0.41, 0.55)); }
    for (i, edge) in game.power_edges.iter().enumerate() {
        let a = world(edge.a); let b = world(edge.b); let mid = (a + b) / 2.0 + Vec2::new(0.0, -TILE * 0.35);
        let points: Vec<Vec2> = (0..=14).map(|k| { let t = k as f32 / 14.0; a * (1.0-t)*(1.0-t) + mid * 2.0*(1.0-t)*t + b*t*t }).collect();
        let color = if edge.overload { Color::srgb(0.95, 0.25, 0.14) } else if edge.load > 0.75 { Color::srgb(0.9, 0.55, 0.15) } else { Color::srgb(0.5, 0.6, 0.62) };
        gizmos.linestrip_2d(points, color);
        let t = (time.elapsed_seconds() * 0.18 + i as f32 * 0.17) % 1.0;
        gizmos.circle_2d(a * (1.0-t)*(1.0-t) + mid * 2.0*(1.0-t)*t + b*t*t, 2.2, Color::srgb(0.7, 0.95, 0.88));
    }
    for d in &game.designations {
        let p = v2(d.x, d.y);
        rect_gizmo(&mut gizmos, p, Vec2::splat(TILE - 4.0), Color::srgba(0.95, 0.65, 0.2, 0.8));
        gizmos.line_2d(p + Vec2::new(-TILE*0.35, -TILE*0.38), p + Vec2::new(-TILE*0.35 + TILE * 0.7 * (d.progress / d.need).clamp(0.0, 1.0), -TILE*0.38), amber);
    }
    for u in &game.units {
        if u.selected { gizmos.circle_2d(world(u.pos), TILE * 0.4, Color::srgb(0.45, 0.85, 0.88)); }
        if u.hp < u.max_hp {
            let p = world(u.pos) + Vec2::new(0.0, TILE * 0.45);
            gizmos.line_2d(p - Vec2::new(18.0, 0.0), p + Vec2::new(18.0, 0.0), Color::srgb(0.15,0.1,0.1));
            gizmos.line_2d(p - Vec2::new(18.0, 0.0), p + Vec2::new(-18.0 + 36.0 * (u.hp/u.max_hp).clamp(0.0,1.0), 0.0), Color::srgb(0.4,0.85,0.85));
        }
    }
    for b in &game.buildings {
        if Some(b.id) == game.selected_building { rect_gizmo(&mut gizmos, world(b.pos()), Vec2::splat(TILE * 1.2), Color::srgb(1.0, 0.72, 0.3)); }
        if b.hp < b.max_hp {
            let p = world(b.pos()) + Vec2::new(0.0, TILE * 0.55);
            gizmos.line_2d(p - Vec2::new(20.0,0.0), p + Vec2::new(20.0,0.0), Color::srgb(0.15,0.1,0.1));
            gizmos.line_2d(p - Vec2::new(20.0,0.0), p + Vec2::new(-20.0 + 40.0*(b.hp/b.max_hp).clamp(0.0,1.0),0.0), Color::srgb(0.9,0.55,0.2));
        }
    }
    if game.tile(game.enemy_core.0, game.enemy_core.1).map(|t| t.explored).unwrap_or(false) && game.enemy_core_hp < game.enemy_core_max {
        let p = world(Vec2::new(game.enemy_core.0 as f32, game.enemy_core.1 as f32)) + Vec2::new(0.0, TILE * 0.8);
        gizmos.line_2d(p - Vec2::new(35.0,0.0), p + Vec2::new(35.0,0.0), Color::srgb(0.15,0.1,0.1));
        gizmos.line_2d(p - Vec2::new(35.0,0.0), p + Vec2::new(-35.0 + 70.0*(game.enemy_core_hp/game.enemy_core_max).clamp(0.0,1.0),0.0), Color::srgb(0.9,0.25,0.18));
    }
    for s in &game.shots { gizmos.line_2d(world(s.a), world(s.b), Color::srgb(s.color[0], s.color[1], s.color[2])); }
    for p in &game.particles { gizmos.circle_2d(world(p.pos), p.size.max(1.0), Color::srgba(p.color[0],p.color[1],p.color[2],(p.life/p.max).clamp(0.0,1.0))); }
    if let UiMode::Build(kind) = ui.mode {
        let (x, y) = ui.mouse_tile; let p = v2(x, y);
        let ok = game.can_place(kind, x, y).is_ok();
        rect_gizmo(&mut gizmos, p, Vec2::splat(TILE - 2.0), if ok { Color::srgb(0.4,0.85,0.55) } else { Color::srgb(0.9,0.25,0.2) });
        if kind == BKind::Pole {
            let range = if game.has_tech(Tech::Power2) { 22.0 } else { 12.0 } * TILE;
            gizmos.circle_2d(p, range, Color::srgba(0.4,0.8,0.65,0.5));
            for b in game.buildings.iter().filter(|b| b.kind == BKind::Pole || b.kind == BKind::Core) {
                let d = b.pos().distance(Vec2::new(x as f32, y as f32));
                if d < 26.0 { gizmos.line_2d(p, world(b.pos()), if d <= range / TILE { Color::srgb(0.4,0.85,0.55) } else { Color::srgb(0.9,0.25,0.2) }); }
            }
        }
    }
    if ui.dragging {
        let a = ui.drag_start * TILE; let b = ui.drag_current * TILE;
        let color = match ui.mode { UiMode::Mine => Color::srgb(0.95,0.62,0.2), _ => Color::srgb(0.4,0.8,0.85) };
        rect_gizmo(&mut gizmos, (a + b) / 2.0, (a - b).abs().max(Vec2::splat(4.0)), color);
    }
    if !ui.link_sources.is_empty() {
        for id in &ui.link_sources { if let Some(b) = game.building(*id) { rect_gizmo(&mut gizmos, world(b.pos()), Vec2::splat(TILE), Color::srgb(0.4,0.85,0.88)); } }
    }
}

pub fn cull_terrain(
    cameras: Query<(&Transform, &OrthographicProjection), With<Camera2d>>,
    mut visuals: Query<(&mut Visibility, Option<&TileVisual>, Option<&OreVisual>)>,
) {
    let Ok((camera, projection)) = cameras.get_single() else { return };
    let area = projection.area;
    let center = camera.translation.truncate();
    let min = center + area.min - Vec2::splat(TILE * 2.0);
    let max = center + area.max + Vec2::splat(TILE * 2.0);
    for (mut visibility, tile, ore) in visuals.iter_mut() {
        let (x, y) = if let Some(t) = tile { (t.x, t.y) } else if let Some(o) = ore { (o.x, o.y) } else { continue };
        let p = Vec2::new(x as f32 * TILE, y as f32 * TILE);
        *visibility = if p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y { Visibility::Inherited } else { Visibility::Hidden };
    }
}
