//! Health over units and buildings: a bar in its own dark frame, shown while
//! something is hurt, or selected with few others. Mine run from green through yellow to red;
//! an enemy's is red all the way, so a glance at a crowd tells the sides apart.
//! A building at work shows how far it is instead, in amber.

use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::renderer::building_gen::building_width;
use crate::renderer::selection::{Side, fit_to_parent, side_of};
use crate::renderer::measure::ArtMeasures;
use crate::renderer::zoom_lod::ZoomTier;
use crate::setup::BuildingMesh;
use crate::yard_view::LookedAfter;
use cc_core::components::{Building, BuildingKind, Dead, Health, Owner, Selected, UnderConstruction};

/// The two sprites of a building's bar, as children of it. The bars of units
/// are drawn with them (`figures::marks`).
#[derive(Component)]
pub struct HealthBar {
    frame: Entity,
    fill: Entity,
}

#[derive(Component)]
pub struct HealthBarFrame;

#[derive(Component)]
pub struct HealthBarFill;

/// Bars are children of the building they track, whose scale changes while it
/// rises, so each frame they are fitted to it after all of Update.
pub struct HealthBarPlugin;

impl Plugin for HealthBarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArtMeasures>()
            .add_systems(Update, spawn_health_bars)
            .add_systems(
                PostUpdate,
                update_health_bars
                    .before(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

/// With more than this selected, full bars say nothing and hide the fight.
pub const FEW: usize = 6;

/// Dark rim around the fill, in map pixels.
pub const RIM: f32 = 1.5;
/// Between a figure's head and its bar.
pub const GAP: f32 = 5.0;
const WORK_COLOR: Color = Color::srgb(1.0, 0.72, 0.2);
pub const FRAME_Z: f32 = 0.02;
pub const FILL_Z: f32 = 0.022;

/// Size of a bar's fill and its height above the owner's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BarLayout {
    size: Vec2,
    rise: f32,
}

fn building_bar(kind: BuildingKind) -> BarLayout {
    let width = building_width(kind);
    BarLayout {
        size: Vec2::new(width * 0.54, 6.0),
        rise: width * 0.46,
    }
}

pub fn health_ratio(health: &Health) -> f32 {
    if health.max > cc_core::math::FIXED_ZERO {
        (health.current / health.max)
            .to_num::<f32>()
            .clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Mine: green at full health, through yellow, to red. Theirs: red.
pub fn fill_color(side: Side, ratio: f32) -> Color {
    match side {
        Side::Enemy => Color::srgb(1.0, 0.3, 0.22),
        Side::Mine if ratio > 0.5 => Color::srgb(0.95 - 1.3 * (ratio - 0.5), 0.88, 0.25),
        Side::Mine => Color::srgb(1.0, 0.25 + 1.2 * ratio, 0.2),
    }
}

fn spawn_health_bars(
    mut commands: Commands,
    owners: Query<
        Entity,
        (With<BuildingMesh>, With<Health>, Without<HealthBar>),
    >,
) {
    for entity in owners.iter() {
        let sprite = |color| (Sprite::from_color(color, Vec2::ZERO), Visibility::Hidden);
        let frame = commands
            .spawn((HealthBarFrame, sprite(Color::srgba(0.05, 0.05, 0.08, 0.9))))
            .id();
        let fill = commands.spawn((HealthBarFill, sprite(Color::WHITE))).id();
        commands
            .entity(entity)
            .insert(HealthBar { frame, fill })
            .add_children(&[frame, fill]);
    }
}

fn update_health_bars(
    tier: Res<ZoomTier>,
    owners: Query<
        (
            &HealthBar,
            &Health,
            &Transform,
            &Owner,
            (Has<Selected>, Has<LookedAfter>, Has<Dead>),
            (&Building, Option<&UnderConstruction>),
        ),
        (Without<HealthBarFrame>, Without<HealthBarFill>),
    >,
    mut sprites: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        Or<(With<HealthBarFrame>, With<HealthBarFill>)>,
    >,
) {
    for (bar, health, parent, owner, (selected, looked_after, dead), (building, work)) in owners.iter() {
        let (ratio, color) = match work {
            Some(work) => (work.progress_f32().clamp(0.0, 1.0), WORK_COLOR),
            None => {
                let ratio = health_ratio(health);
                (ratio, fill_color(side_of(owner), ratio))
            }
        };
        let show = (ratio < 1.0 || looked_after || selected) && !dead && *tier == ZoomTier::Tactical;
        let layout = building_bar(building.kind);
        let fill = layout.size.x * ratio;
        // The fill's left edge stays on the frame's left edge.
        let left = (fill - layout.size.x) / 2.0;
        let mut put = |entity: Entity, size: Vec2, at: Vec3, color: Option<Color>| {
            let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(entity) else {
                return;
            };
            let want = if show { Visibility::Inherited } else { Visibility::Hidden };
            visibility.set_if_neq(want);
            if show {
                sprite.custom_size = Some(size);
                *transform = fit_to_parent(parent, at);
                if let Some(color) = color {
                    sprite.color = color;
                }
            }
        };
        let frame_at = Vec3::new(0.0, layout.rise, FRAME_Z);
        put(bar.frame, layout.size + 2.0 * RIM, frame_at, None);
        put(
            bar.fill,
            Vec2::new(fill, layout.size.y),
            Vec3::new(left, layout.rise, FILL_Z),
            Some(color),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::math::fixed_from_i32;

    fn app_with_bar(current: i32, scale: f32) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, HealthBarPlugin));
        app.init_resource::<ZoomTier>();
        let health = Health {
            current: fixed_from_i32(current),
            max: fixed_from_i32(100),
        };
        let house = app
            .world_mut()
            .spawn((
                BuildingMesh,
                Building { kind: BuildingKind::CatTree },
                Owner { player_id: 1 },
                health,
                Transform::from_xyz(100.0, 50.0, 0.0).with_scale(Vec3::splat(scale)),
                Visibility::default(),
            ))
            .id();
        (app, house)
    }

    /// Regression: bars that baked in `1 / parent_scale` when their parent was
    /// still at scale 0 rendered as screen-wide slabs once it had grown.
    #[test]
    fn a_bar_keeps_its_size_while_its_parent_grows_from_nothing() {
        let (mut app, house) = app_with_bar(50, 0.0);
        app.update();
        let expected = building_bar(BuildingKind::CatTree).size.x + 2.0 * RIM;
        for scale in [0.02, 0.3, 0.5, 0.51] {
            app.world_mut().get_mut::<Transform>(house).unwrap().scale = Vec3::splat(scale);
            app.update();
            let frame = app.world().get::<HealthBar>(house).unwrap().frame;
            let global = app.world().get::<GlobalTransform>(frame).unwrap();
            let size = app.world().get::<Sprite>(frame).unwrap().custom_size.unwrap();
            let width = size.x * global.scale().x;
            assert!((width - expected).abs() < 1e-2, "{width} at parent scale {scale}");
        }
    }

    #[test]
    fn an_unhurt_building_shows_no_bar_until_selected() {
        let (mut app, house) = app_with_bar(100, 0.3);
        let shown = |app: &App| {
            let frame = app.world().get::<HealthBar>(house).unwrap().frame;
            *app.world().get::<Visibility>(frame).unwrap() != Visibility::Hidden
        };
        app.update();
        app.update();
        assert!(!shown(&app));
        app.world_mut().entity_mut(house).insert(Selected);
        app.update();
        assert!(shown(&app));
    }

    #[test]
    fn my_bar_turns_from_green_to_red() {
        let full = fill_color(Side::Mine, 1.0).to_srgba();
        let low = fill_color(Side::Mine, 0.1).to_srgba();
        assert!(full.green > full.red);
        assert!(low.red > low.green);
    }
}
