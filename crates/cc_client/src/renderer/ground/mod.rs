//! The ground of a map: one mesh, one small shader, one draw.

pub mod mesh;
mod noise;
pub mod palette;
pub mod relief;
pub mod scatter;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use cc_core::terrain::TerrainType;
use cc_sim::resources::MapResource;

/// Everything drawn for the map itself: ground, trees, fog. It comes and goes
/// with the mission.
#[derive(Component)]
pub struct MapVisual;

/// The ground lies below everything.
const GROUND_Z: f32 = -10.0;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct LookUniform {
    base: Vec4,
    tint: Vec4,
}

#[derive(ShaderType, Clone, Debug)]
struct GroundUniform {
    size: Vec4,
    backdrop: Vec4,
    looks: [LookUniform; TerrainType::ALL.len()],
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct GroundMaterial {
    #[uniform(0)]
    uniform: GroundUniform,
    #[texture(1, filterable = false)]
    tiles: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    noise: Handle<Image>,
}

impl Material2d for GroundMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://cc_client/renderer/ground/ground.wgsl".into()
    }

    // Drawn back to front within the mesh, so it must not write depth.
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The noise the ground and the fog share.
#[derive(Resource, Clone)]
pub struct GroundNoise(pub Handle<Image>);

pub struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ground.wgsl");
        app.add_plugins(Material2dPlugin::<GroundMaterial>::default());
        let noise = app.world_mut().resource_mut::<Assets<Image>>().add(noise::picture());
        app.insert_resource(GroundNoise(noise));
    }
}

pub fn spawn_ground(
    mut commands: Commands,
    map_res: Res<MapResource>,
    noise: Res<GroundNoise>,
    backdrop: Res<ClearColor>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let map = &map_res.map;
    let floor = mesh::Floor::new(map);
    let tiles = images.add(Image::new(
        Extent3d { width: map.width, height: map.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        mesh::tile_texels(map, &floor),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let looks = TerrainType::ALL.map(|kind| {
        let look = palette::look(kind);
        LookUniform {
            base: palette::linear(look.base).extend(f32::from(look.layer)),
            tint: palette::linear(look.patch).extend(0.0),
        }
    });
    commands.spawn((
        MapVisual,
        Mesh2d(meshes.add(mesh::build(map, &floor))),
        MeshMaterial2d(materials.add(GroundMaterial {
            uniform: GroundUniform {
                size: Vec4::new(map.width as f32, map.height as f32, 0.0, 0.0),
                backdrop: backdrop.0.to_linear().to_vec4(),
                looks,
            },
            tiles,
            noise: noise.0.clone(),
        })),
        Transform::from_xyz(0.0, 0.0, GROUND_Z),
        NoFrustumCulling,
    ));
}
