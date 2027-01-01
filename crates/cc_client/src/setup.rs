use bevy::prelude::*;

use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos, depth_z, world_to_screen};
use cc_core::components::Berries;
use cc_sim::campaign::yard::DepositPicture;
use cc_core::map_format::{MapDefinition, ResourceKind};
use cc_core::terrain::ELEVATION_PIXEL_OFFSET;
use cc_sim::resources::MapResource;

use crate::renderer::resource_nodes::{DEPOSIT_SIZE, ResourceNodeSprites};

/// Marker to distinguish unit entities from tile entities in queries.
#[derive(Component)]
pub struct UnitMesh;

/// Marker for building entities in the renderer.
#[derive(Component)]
pub struct BuildingMesh;

/// Build a GameMap from inline mission tile data.
pub(crate) fn game_map_from_inline(
    width: u32,
    height: u32,
    tiles: &[cc_core::terrain::TerrainType],
    elevation: &[u8],
) -> cc_core::map::GameMap {
    let mut map = cc_core::map::GameMap::new(width, height);
    for (i, (terrain, elev)) in tiles.iter().zip(elevation.iter()).enumerate() {
        let x = (i as u32 % width) as i32;
        let y = (i as u32 / width) as i32;
        if let Some(tile) = map.get_mut(GridPos::new(x, y)) {
            tile.terrain = *terrain;
            tile.elevation = *elev;
        }
    }
    map
}

/// Set a single tile in an inline map tile/elevation array.
pub(crate) fn set_tile(
    tiles: &mut [cc_core::terrain::TerrainType],
    elevation: &mut [u8],
    x: i32,
    y: i32,
    terrain: cc_core::terrain::TerrainType,
    elev: u8,
    width: u32,
    height: u32,
) {
    if x >= 0 && y >= 0 && (x as u32) < width && (y as u32) < height {
        let idx = y as usize * width as usize + x as usize;
        tiles[idx] = terrain;
        elevation[idx] = elev;
    }
}

/// PreStartup: spawn the camera. The world itself (map, units, tiles) is built
/// by `mission_loader` when a mission or skirmish starts.
pub fn setup_game(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Transform::default(),
        Projection::Orthographic(OrthographicProjection {
            // One map pixel on one screen pixel: a tile is 64 wide.
            scale: 1.0,
            ..OrthographicProjection::default_2d()
        }),
    ));
}

/// Spawn a generated map's resource deposits. Run by `mission_loader` after
/// the map resource is set. Raccoons find scrap where others find fish.
pub fn spawn_deposits(
    In((map_def, scrap)): In<(MapDefinition, bool)>,
    mut commands: Commands,
    map_res: Res<MapResource>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    resource_sprites: Option<Res<ResourceNodeSprites>>,
) {
    for resource in &map_def.resources {
        let grid = GridPos::new(resource.pos.0, resource.pos.1);
        let world = WorldPos::from_grid(grid);
        let screen = world_to_screen(world);
        let elevation_offset = map_res.map.elevation_at(grid) as f32 * ELEVATION_PIXEL_OFFSET;

        let (resource_type, remaining) = match resource.kind {
            ResourceKind::FishPond => (ResourceType::Food, 1500),
            ResourceKind::BerryBush => (ResourceType::Food, 800),
            ResourceKind::GpuDeposit => (ResourceType::GpuCores, 1000),
            ResourceKind::MonkeyMine => (ResourceType::Nft, 500),
        };

        let heap = match resource.kind {
            ResourceKind::FishPond if scrap => Some("junk_mountain_3"),
            ResourceKind::BerryBush if scrap => Some("tires"),
            _ => None,
        };
        let mut deposit = if let Some(heap) = heap {
            commands.spawn((
                Position { world },
                Velocity::zero(),
                GridCell { pos: grid },
                ResourceDeposit { resource_type, remaining },
                DepositPicture(heap.into()),
            ))
        } else if let Some(ref res_sprites) = resource_sprites {
            commands.spawn((
                Position { world },
                Velocity::zero(),
                GridCell { pos: grid },
                ResourceDeposit {
                    resource_type,
                    remaining,
                },
                Sprite {
                    image: res_sprites.get(resource.kind),
                    custom_size: Some(DEPOSIT_SIZE),
                    ..default()
                },
                Transform::from_xyz(
                    screen.x,
                    -screen.y + elevation_offset,
                    depth_z(world) - 0.1,
                ),
            ))
        } else {
            // Fallback: colored rectangle
            let color = match resource.kind {
                ResourceKind::FishPond => Color::srgb(0.2, 0.6, 0.9),
                ResourceKind::BerryBush => Color::srgb(0.8, 0.3, 0.5),
                ResourceKind::GpuDeposit => Color::srgb(0.3, 0.9, 0.3),
                ResourceKind::MonkeyMine => Color::srgb(0.9, 0.7, 0.1),
            };
            let deposit_mesh = meshes.add(Rectangle::new(20.0, 20.0));
            let deposit_mat = materials.add(ColorMaterial::from_color(color));
            commands.spawn((
                Position { world },
                Velocity::zero(),
                GridCell { pos: grid },
                ResourceDeposit {
                    resource_type,
                    remaining,
                },
                Mesh2d(deposit_mesh),
                MeshMaterial2d(deposit_mat),
                Transform::from_xyz(
                    screen.x,
                    -screen.y + elevation_offset,
                    depth_z(world) - 0.1,
                ),
            ))
        };
        if resource.kind == ResourceKind::BerryBush {
            deposit.insert(Berries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::terrain::TerrainType;

    #[test]
    fn game_map_from_inline_basic() {
        let tiles = vec![
            TerrainType::Grass,
            TerrainType::Rock,
            TerrainType::Water,
            TerrainType::Road,
            TerrainType::Forest,
            TerrainType::Shallows,
        ];
        let elevation = vec![0, 2, 0, 1, 1, 0];
        let map = game_map_from_inline(3, 2, &tiles, &elevation);
        assert_eq!(map.width, 3);
        assert_eq!(map.height, 2);
        // (0,0) = Grass, elev 0
        assert_eq!(map.terrain_at(GridPos::new(0, 0)), Some(TerrainType::Grass));
        assert_eq!(map.elevation_at(GridPos::new(0, 0)), 0);
        // (1,0) = Rock, elev 2
        assert_eq!(map.terrain_at(GridPos::new(1, 0)), Some(TerrainType::Rock));
        assert_eq!(map.elevation_at(GridPos::new(1, 0)), 2);
        // (2,0) = Water, elev 0
        assert_eq!(map.terrain_at(GridPos::new(2, 0)), Some(TerrainType::Water));
        // (0,1) = Road, elev 1
        assert_eq!(map.terrain_at(GridPos::new(0, 1)), Some(TerrainType::Road));
        assert_eq!(map.elevation_at(GridPos::new(0, 1)), 1);
        // Passability
        assert!(map.is_passable(GridPos::new(0, 0))); // Grass
        assert!(!map.is_passable(GridPos::new(1, 0))); // Rock
        assert!(!map.is_passable(GridPos::new(2, 0))); // Water (base)
        assert!(map.is_passable(GridPos::new(0, 1))); // Road
    }

    #[test]
    fn game_map_from_inline_demo_canyon() {
        let ron_str = include_str!("../../../assets/campaign/demo_canyon.ron");
        let mission: cc_core::mission::MissionDefinition = ron::from_str(ron_str).unwrap();
        let cc_core::mission::MissionMap::Inline {
            width,
            height,
            tiles,
            elevation,
        } = &mission.map
        else {
            panic!("Expected Inline");
        };
        let map = game_map_from_inline(*width, *height, tiles, elevation);
        assert_eq!(map.width, 80);
        assert_eq!(map.height, 48);
        // P0 HQ position (10,10) should be passable grass
        assert!(map.is_passable(GridPos::new(10, 10)));
        assert_eq!(map.elevation_at(GridPos::new(10, 10)), 1);
        // P1 HQ position (70,38) should be passable grass
        assert!(map.is_passable(GridPos::new(70, 38)));
        assert_eq!(map.elevation_at(GridPos::new(70, 38)), 1);
        // Top wall is rock
        assert_eq!(map.terrain_at(GridPos::new(40, 0)), Some(TerrainType::Rock));
        assert_eq!(map.elevation_at(GridPos::new(40, 0)), 2);
        // River center is water
        assert_eq!(
            map.terrain_at(GridPos::new(30, 23)),
            Some(TerrainType::Water)
        );
    }
}
