use bevy::prelude::*;

use cc_core::components::ProjectileKind;

/// Resource holding per-kind projectile sprite handles.
#[derive(Resource)]
pub struct ProjectileSprites {
    pub sprites: [Handle<Image>; 6],
}

/// Map ProjectileKind to array index.
pub fn kind_to_index(kind: ProjectileKind) -> usize {
    match kind {
        ProjectileKind::Spit => 0,
        ProjectileKind::LaserBeam => 1,
        ProjectileKind::SonicWave => 2,
        ProjectileKind::MechShot => 3,
        ProjectileKind::Explosive => 4,
        ProjectileKind::Generic => 5,
    }
}

/// Size of the square picture on the map; the shot fills about two thirds of it.
pub fn kind_size(kind: ProjectileKind) -> Vec2 {
    Vec2::splat(match kind {
        ProjectileKind::Spit => 17.0,
        ProjectileKind::LaserBeam => 22.0,
        ProjectileKind::SonicWave => 22.0,
        ProjectileKind::MechShot => 20.0,
        ProjectileKind::Explosive => 22.0,
        ProjectileKind::Generic => 14.0,
    })
}

const ALL_KINDS: [ProjectileKind; 6] = [
    ProjectileKind::Spit,
    ProjectileKind::LaserBeam,
    ProjectileKind::SonicWave,
    ProjectileKind::MechShot,
    ProjectileKind::Explosive,
    ProjectileKind::Generic,
];

fn kind_slug(kind: ProjectileKind) -> &'static str {
    match kind {
        ProjectileKind::Spit => "spit",
        ProjectileKind::LaserBeam => "laser_beam",
        ProjectileKind::SonicWave => "sonic_wave",
        ProjectileKind::MechShot => "mech_shot",
        ProjectileKind::Explosive => "explosive",
        ProjectileKind::Generic => "generic",
    }
}

/// Load the pictures of the shots (tools/draw_cast.py draws them).
pub fn load_projectile_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    let sprites = ALL_KINDS
        .map(|kind| asset_server.load(format!("sprites/projectiles/{}.png", kind_slug(kind))));
    commands.insert_resource(ProjectileSprites { sprites });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_picture() {
        for (i, kind) in ALL_KINDS.iter().enumerate() {
            assert_eq!(kind_to_index(*kind), i);
            let path = format!("sprites/projectiles/{}.png", kind_slug(*kind));
            assert!(crate::content::asset_exists(&path), "{path}");
        }
    }
}
