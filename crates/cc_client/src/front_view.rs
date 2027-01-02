//! "Gathering 9/14" over an army of the player's that waits for its last ones
//! before it goes in.

use bevy::prelude::*;

use cc_core::components::{Dead, MoveTarget, Owner, Position};
use cc_core::coords::WorldPos;
use cc_sim::campaign::front::{Gathering, Marches, Place};
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{GameState, MapResource};

use crate::LOCAL_PLAYER;
use crate::renderer::ground::relief::on_ground;

/// Over the fog, under every screen.
const Z: f32 = 101.6;
/// So far over the feet of the one who stands highest on the screen, in map
/// pixels.
const ABOVE: f32 = 84.0;
const SIZE: f32 = 21.0;

#[derive(Component)]
pub struct GatherSign;

pub fn draw_gathering(
    mut commands: Commands,
    map: Res<MapResource>,
    marches: Res<Marches>,
    (game, campaign): (Res<GameState>, Res<CampaignState>),
    eye: Single<&Projection, With<Camera2d>>,
    waiting: Query<(&Position, &Owner), (With<Place>, Without<MoveTarget>, Without<Dead>)>,
    mut signs: Query<(Entity, &mut Transform, &mut Text2d), With<GatherSign>>,
) {
    let armies = marches.gathering(LOCAL_PLAYER);
    let army = armies.reduce(|a, b| Gathering { there: a.there + b.there, of: a.of + b.of, ..a });
    let Some(army) = army.filter(|_| crate::moments::over(&game, &campaign).is_none()) else {
        for (sign, ..) in signs.iter() {
            commands.entity(sign).despawn();
        }
        return;
    };
    let feet = waiting.iter().filter(|(_, o)| o.player_id == LOCAL_PLAYER).map(|(at, _)| on_ground(&map.map, at.world));
    let (n, across, top) = feet.fold((0.0, 0.0, f32::MIN), |(n, x, top), at| (n + 1.0, x + at.x, top.max(at.y)));
    let at = match n > 0.0 {
        true => Vec2::new(across / n, top),
        false => on_ground(&map.map, WorldPos::from_grid(army.middle)),
    };
    // As large on the screen from far away as from near.
    let scale = match *eye {
        Projection::Orthographic(lens) => lens.scale.max(0.8),
        _ => 1.0,
    };
    let at = Transform::from_translation((at + Vec2::Y * ABOVE).extend(Z)).with_scale(Vec3::splat(scale));
    let says = format!("Gathering {}/{}", army.there, army.of);
    if let Some((_, mut place, mut text)) = signs.iter_mut().next() {
        place.translation = place.translation.lerp(at.translation, 0.15);
        place.scale = at.scale;
        if text.0 != says {
            text.0 = says;
        }
        return;
    }
    commands.spawn((
        GatherSign,
        Text2d::new(says),
        TextFont { font_size: SIZE, ..default() },
        TextColor(Color::srgb(0.62, 1.0, 0.66)),
        bevy::sprite::Text2dShadow { offset: Vec2::new(1.5, -1.5), color: Color::BLACK },
        at,
    ));
}
