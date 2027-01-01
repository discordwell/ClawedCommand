//! The pictures of resource deposits (drawn by tools/draw_ground.py).

use bevy::prelude::*;

use cc_core::components::{Position, ResourceDeposit, ResourceType};
use cc_core::coords::depth_z;
use cc_core::map_format::ResourceKind;
use cc_sim::campaign::yard::DepositPicture;
use cc_sim::resources::MapResource;

use crate::renderer::ground::relief::on_ground;

/// Width and height of a deposit in the world, in pixels: a little more than a tile.
pub const DEPOSIT_SIZE: Vec2 = Vec2::splat(72.0);

#[derive(Resource)]
pub struct ResourceNodeSprites {
    fish_pond: Handle<Image>,
    berry_bush: Handle<Image>,
    gpu_deposit: Handle<Image>,
    monkey_mine: Handle<Image>,
}

impl ResourceNodeSprites {
    pub fn get(&self, kind: ResourceKind) -> Handle<Image> {
        match kind {
            ResourceKind::FishPond => self.fish_pond.clone(),
            ResourceKind::BerryBush => self.berry_bush.clone(),
            ResourceKind::GpuDeposit => self.gpu_deposit.clone(),
            ResourceKind::MonkeyMine => self.monkey_mine.clone(),
        }
    }
}

/// A pond without fish is a shadow of itself.
pub fn fade_empty_deposits(mut deposits: Query<(&ResourceDeposit, &mut Sprite), Changed<ResourceDeposit>>) {
    for (deposit, mut sprite) in &mut deposits {
        if deposit.remaining == 0 {
            sprite.color = Color::srgba(0.45, 0.45, 0.5, 0.45);
        }
    }
}

/// Give the deposits a mission lays out their picture. Those of a generated map
/// come with one.
pub fn draw_deposits(
    mut commands: Commands,
    map: Res<MapResource>,
    assets: Res<AssetServer>,
    ponds: Option<Res<ResourceNodeSprites>>,
    new: Query<
        (Entity, &Position, &ResourceDeposit, Option<&DepositPicture>),
        (Without<Sprite>, Without<Mesh2d>),
    >,
) {
    let Some(ponds) = ponds else { return };
    for (entity, pos, deposit, picture) in new.iter() {
        let (image, size) = match picture {
            Some(DepositPicture(name)) => {
                (assets.load(format!("sprites/scenery/{name}.png")), Vec2::splat(112.0))
            }
            None => {
                let kind = match deposit.resource_type {
                    ResourceType::Food => ResourceKind::FishPond,
                    ResourceType::GpuCores => ResourceKind::GpuDeposit,
                    ResourceType::Nft => ResourceKind::MonkeyMine,
                };
                (ponds.get(kind), DEPOSIT_SIZE)
            }
        };
        let foot = if picture.is_some() { Vec2::Y * size.y * 0.3 } else { Vec2::ZERO };
        commands.entity(entity).insert((
            Sprite { image, custom_size: Some(size), ..default() },
            Transform::from_translation(
                (on_ground(&map.map, pos.world) + foot).extend(depth_z(pos.world) - 0.1),
            ),
        ));
    }
}

pub fn load_resource_sprites(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(ResourceNodeSprites {
        fish_pond: server.load("sprites/resources/fish_pond.png"),
        berry_bush: server.load("sprites/resources/berry_bush.png"),
        gpu_deposit: server.load("sprites/resources/gpu_deposit.png"),
        monkey_mine: server.load("sprites/resources/monkey_mine.png"),
    });
}
