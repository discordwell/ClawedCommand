//! The pictures of resource deposits (drawn by tools/draw_ground.py).

use bevy::prelude::*;

use cc_core::map_format::ResourceKind;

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

pub fn load_resource_sprites(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(ResourceNodeSprites {
        fish_pond: server.load("sprites/resources/fish_pond.png"),
        berry_bush: server.load("sprites/resources/berry_bush.png"),
        gpu_deposit: server.load("sprites/resources/gpu_deposit.png"),
        monkey_mine: server.load("sprites/resources/monkey_mine.png"),
    });
}
