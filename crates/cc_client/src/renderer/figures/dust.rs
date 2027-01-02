//! What feet leave behind: a puff where somebody heavy treads or somebody
//! quick pushes off, drops where the ground is under water.

use bevy::prelude::*;

use cc_core::components::{Dead, Position};
use cc_core::terrain::TerrainType;
use cc_puppet::rig::Gait;
use cc_sim::resources::MapResource;

use super::{Figure, Figures};
use crate::renderer::hits::{puff, scatter};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::tweens::TweenState;
use crate::renderer::units::Facing;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};

/// Dust may not crowd out what tells of blows.
const ROOM: usize = MAX_PARTICLES / 3;

const DRY: Color = Color::srgb(0.83, 0.76, 0.62);
const DROP: Color = Color::srgb(0.84, 0.95, 1.0);

pub fn kick_up(
    mut commands: Commands,
    images: Option<Res<MarkImages>>,
    figures: Option<Res<Figures>>,
    map: Res<MapResource>,
    present: Query<(), With<Particle>>,
    mut walkers: Query<
        (&mut Figure, &Position, &Transform, &TweenState, &Facing, &InheritedVisibility),
        Without<Dead>,
    >,
    mut n: Local<u32>,
) {
    let (Some(images), Some(figures)) = (images, figures) else {
        return;
    };
    let mut room = ROOM.saturating_sub(present.iter().count());
    for (mut figure, pos, at, stance, facing, seen) in walkers.iter_mut() {
        // Two treads in a round of steps.
        let tread = (figure.moment.stride * 2.0) as u32;
        if tread == figure.tread {
            continue;
        }
        figure.tread = tread;
        let puppet = figures.puppet_at(figure.puppet);
        let flies = matches!(puppet.gait, Gait::Flap | Gait::Float) || stance.aloft();
        if figure.moment.walk < 0.6 || !seen.get() || flies || room == 0 {
            continue;
        }
        *n = n.wrapping_add(3);
        let wet = matches!(
            map.map.terrain_at(pos.world.to_grid()),
            Some(TerrainType::Shallows | TerrainType::Water)
        );
        let heavy = puppet.heavy;
        // The quick kick up something now and then, the heavy always, others nothing.
        let runs = puppet.gait == Gait::Scamper && scatter(*n) < 0.45;
        if !(wet || heavy > 0.45 || runs) {
            continue;
        }
        room -= 1;
        let back = if facing.left { 1.0 } else { -1.0 };
        let side = Vec2::new((scatter(*n + 1) - 0.5) * stance.size * 0.5 + back * stance.size * 0.18, 2.0);
        let foot = at.translation.truncate() - stance.offset + side;
        let (color, size, rise) = if wet {
            (DROP, 7.0 + 5.0 * heavy, 17.0)
        } else {
            (DRY, 6.0 + 8.0 * heavy, 7.0)
        };
        commands.spawn((
            Particle::moving(0.38 + 0.2 * heavy, Vec2::new(back * 13.0, rise), 0.55, 1.35).fading(0.55, 0.0),
            puff(&images, color, size),
            Transform::from_translation(foot.extend(at.translation.z + 0.001)),
        ));
    }
}
