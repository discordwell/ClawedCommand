//! The ground of a map: one mesh, one small shader, one draw.

pub mod detail;
pub mod mesh;
mod noise;
pub mod palette;
pub mod relief;
pub mod scatter;
mod scatter_sheet;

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

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Opaque
    }
}

impl GroundMaterial {
    pub fn set_plain(&mut self, plain: bool) {
        self.uniform.size.z = f32::from(u8::from(plain));
    }
}

/// The noise the ground and the fog share.
#[derive(Resource, Clone)]
pub struct GroundNoise(pub Handle<Image>);

/// Lava, poison, floods and broken ground as last drawn.
#[derive(Resource, Default)]
pub struct GroundChanges {
    flags: Vec<u8>,
    /// Goes up with every change.
    pub version: u32,
}

/// Draw what missions do to the ground while they run.
fn show_changed_ground(
    map_res: Res<MapResource>,
    mut drawn: ResMut<GroundChanges>,
    ground: Query<&MeshMaterial2d<GroundMaterial>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let map = &map_res.map;
    let flags = map.tiles().iter().map(|t| t.dynamic_flags);
    if flags.clone().eq(drawn.flags.iter().copied()) {
        return;
    }
    // Asking for the material as well makes Bevy bind the new picture to it.
    let Some(material) = ground.iter().next().and_then(|m| materials.get_mut(&m.0)) else {
        return;
    };
    if let Some(image) = images.get_mut(&material.tiles) {
        image.data = Some(mesh::tile_texels(map, &mesh::Floor::new(map)));
    }
    drawn.flags = flags.collect();
    drawn.version += 1;
}

pub struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ground.wgsl");
        app.add_plugins(Material2dPlugin::<GroundMaterial>::default());
        let noise = app.world_mut().resource_mut::<Assets<Image>>().add(noise::picture());
        app.insert_resource(GroundNoise(noise))
            .init_resource::<GroundChanges>()
            .init_resource::<detail::Detail>()
            .add_systems(
                Update,
                (show_changed_ground, detail::watch_speed, detail::apply_detail).chain(),
            );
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
    mut changes: ResMut<GroundChanges>,
    detail: Res<detail::Detail>,
) {
    let map = &map_res.map;
    changes.flags = map.tiles().iter().map(|t| t.dynamic_flags).collect();
    changes.version += 1;
    let floor = mesh::Floor::new(map);
    let tiles = images.add(Image::new(
        Extent3d { width: map.width, height: map.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        mesh::tile_texels(map, &floor),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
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
                size: Vec4::new(map.width as f32, map.height as f32, detail.plain(), 0.0),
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
