use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::LOCAL_PLAYER;
use crate::renderer::zoom_lod;
use crate::setup::{BuildingMesh, UnitMesh, unit_scale};
use cc_core::components::{Building, BuildingKind, Dead, Health, Owner, UnitKind, UnitType};

/// Marker added to parent unit once health bars have been spawned.
#[derive(Component)]
pub struct HasHealthBar;

/// Marker for health bar background sprite.
#[derive(Component)]
pub struct HealthBarBg;

/// Marker for health bar foreground sprite (the colored fill).
#[derive(Component)]
pub struct HealthBarFg;

/// Health bars are children of the unit or building they track, and that parent's scale
/// changes every frame: the spawn pop starts it at 0, idle breathing wobbles it, and building
/// art is drawn at 0.06-0.1 scale. So every frame, after all Update systems have written the
/// parent's transform and before propagation, each bar's local transform is refit to cancel
/// the parent's current scale. Bars therefore have the same world size at every zoom level.
pub struct HealthBarPlugin;

impl Plugin for HealthBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                spawn_health_bars.run_if(zoom_lod::is_tactical),
                hide_dead_health_bars,
            ),
        )
        .add_systems(
            PostUpdate,
            update_health_bars
                .run_if(zoom_lod::is_tactical)
                .before(TransformSystems::Propagate)
                .before(VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// Bar height in world pixels.
const UNIT_BAR_HEIGHT: f32 = 3.0;
const BUILDING_BAR_HEIGHT: f32 = 6.0;
/// Building bar height above the building's origin, in world pixels.
const BUILDING_BAR_Y_OFFSET: f32 = 40.0;
/// Unit sprites are 128 px frames; the art's top edge sits about this fraction of a frame
/// above the sprite origin.
const UNIT_ART_TOP: f32 = 0.42 * 128.0;
/// Gap between a unit's art and its bar, in world pixels.
const UNIT_BAR_GAP: f32 = 2.0;
/// World-space depth of the bar layers above their parent.
const BG_Z: f32 = 0.02;
const FG_Z: f32 = 0.03;
/// Smallest parent scale the fit divides by. A parent at scale 0 (first spawn-pop frame)
/// then gives the bar a world scale of 0 instead of a NaN transform.
const MIN_PARENT_SCALE: f32 = 1e-3;

/// World-space bar width per unit kind.
fn bar_width_for_kind(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Pawdler | UnitKind::Mouser => 16.0,
        UnitKind::Nuisance | UnitKind::FerretSapper => 20.0,
        UnitKind::Hisser | UnitKind::Yowler | UnitKind::FlyingFox => 22.0,
        UnitKind::Catnapper => 26.0,
        UnitKind::Chonk => 30.0,
        UnitKind::MechCommander => 34.0,
        _ => 18.0,
    }
}

/// World-space bar width per building kind.
fn bar_width_for_building(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::TheBox => 30.0,
        BuildingKind::CatTree | BuildingKind::ServerRack => 28.0,
        BuildingKind::FishMarket | BuildingKind::ScratchingPost | BuildingKind::CatFlap => 24.0,
        BuildingKind::LitterBox | BuildingKind::LaserPointer => 20.0,
        _ => 24.0,
    }
}

/// World-space size of a bar and its height above the owner's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BarLayout {
    width: f32,
    height: f32,
    y_offset: f32,
}

fn bar_layout(unit_type: Option<&UnitType>, building: Option<&Building>) -> BarLayout {
    match (unit_type, building) {
        (Some(ut), _) => BarLayout {
            width: bar_width_for_kind(ut.kind),
            height: UNIT_BAR_HEIGHT,
            y_offset: UNIT_ART_TOP * unit_scale(ut.kind) + UNIT_BAR_GAP,
        },
        (None, Some(b)) => BarLayout {
            width: bar_width_for_building(b.kind),
            height: BUILDING_BAR_HEIGHT,
            y_offset: BUILDING_BAR_Y_OFFSET,
        },
        (None, None) => BarLayout {
            width: 20.0,
            height: BUILDING_BAR_HEIGHT,
            y_offset: BUILDING_BAR_Y_OFFSET,
        },
    }
}

/// Local transform for a bar child that cancels its parent's current scale and rotation,
/// so the bar sits at `world_offset` from the parent with world scale 1.
fn fit_to_parent(parent: &Transform, world_offset: Vec3) -> Transform {
    let scale = parent.scale.x.max(MIN_PARENT_SCALE);
    let unrotate = parent.rotation.inverse();
    Transform {
        translation: unrotate * world_offset / scale,
        rotation: unrotate,
        scale: Vec3::splat(1.0 / scale),
    }
}

fn health_ratio(health: &Health) -> f32 {
    if health.max > cc_core::math::FIXED_ZERO {
        (health.current / health.max)
            .to_num::<f32>()
            .clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Green at full health, through yellow, to red when empty.
fn fill_color(ratio: f32) -> Color {
    if ratio > 0.5 {
        let t = (ratio - 0.5) * 2.0;
        Color::srgb(0.2 + 0.7 * (1.0 - t), 0.9, 0.2)
    } else {
        let t = ratio * 2.0;
        Color::srgb(0.9, 0.9 * t, 0.2 * t)
    }
}

/// Spawn health bar child entities for units and buildings that don't have one yet.
/// They start hidden; `update_health_bars` sizes, places and shows them.
pub fn spawn_health_bars(
    mut commands: Commands,
    owners: Query<
        Entity,
        (
            Or<(With<UnitMesh>, With<BuildingMesh>)>,
            With<Health>,
            Without<HasHealthBar>,
        ),
    >,
) {
    for entity in owners.iter() {
        let bg = commands
            .spawn((
                HealthBarBg,
                Sprite::from_color(Color::srgba(0.1, 0.1, 0.1, 0.8), Vec2::ZERO),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        let fg = commands
            .spawn((
                HealthBarFg,
                Sprite::from_color(Color::srgb(0.2, 0.9, 0.2), Vec2::ZERO),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        commands
            .entity(entity)
            .insert(HasHealthBar)
            .add_children(&[bg, fg]);
    }
}

/// Hide health bars when a unit dies.
pub fn hide_dead_health_bars(
    dead_units: Query<&Children, (Added<Dead>, With<HasHealthBar>)>,
    mut bars: Query<&mut Visibility, Or<(With<HealthBarBg>, With<HealthBarFg>)>>,
) {
    for children in dead_units.iter() {
        for child in children.iter() {
            if let Ok(mut vis) = bars.get_mut(child) {
                *vis = Visibility::Hidden;
            }
        }
    }
}

/// Size, place, color and show or hide every health bar from its owner's current HP and
/// transform. Enemy bars always show; friendly bars show once damaged.
pub fn update_health_bars(
    owners: Query<
        (
            &Health,
            &Transform,
            Option<&UnitType>,
            Option<&Building>,
            &Owner,
            &Children,
        ),
        (
            Or<(With<UnitMesh>, With<BuildingMesh>)>,
            Without<Dead>,
            Without<HealthBarFg>,
            Without<HealthBarBg>,
        ),
    >,
    mut bg_bars: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (With<HealthBarBg>, Without<HealthBarFg>),
    >,
    mut fg_bars: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (With<HealthBarFg>, Without<HealthBarBg>),
    >,
) {
    for (health, parent, unit_type, building, owner, children) in owners.iter() {
        let ratio = health_ratio(health);
        let layout = bar_layout(unit_type, building);
        let show = ratio < 1.0 || owner.player_id != LOCAL_PLAYER;
        let visibility = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let fill_width = layout.width * ratio;

        for child in children.iter() {
            if let Ok((mut sprite, mut transform, mut vis)) = bg_bars.get_mut(child) {
                *vis = visibility;
                sprite.custom_size = Some(Vec2::new(layout.width, layout.height));
                *transform = fit_to_parent(parent, Vec3::new(0.0, layout.y_offset, BG_Z));
            }
            if let Ok((mut sprite, mut transform, mut vis)) = fg_bars.get_mut(child) {
                *vis = visibility;
                sprite.custom_size = Some(Vec2::new(fill_width, layout.height));
                sprite.color = fill_color(ratio);
                // Keep the fill's left edge on the background's left edge.
                let x = (fill_width - layout.width) / 2.0;
                *transform = fit_to_parent(parent, Vec3::new(x, layout.y_offset, FG_Z));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::zoom_lod::ZoomTier;
    use cc_core::math::fixed_from_i32;

    fn world_size(app: &App, bar: Entity) -> Vec2 {
        let world = app.world();
        let global = world.get::<GlobalTransform>(bar).unwrap();
        let size = world.get::<Sprite>(bar).unwrap().custom_size.unwrap();
        size * global.scale().truncate()
    }

    /// Regression: a unit's spawn pop scales it from 0, and bars that baked in
    /// `1 / parent_scale` at that moment rendered as screen-wide slabs once the
    /// unit grew to its normal size.
    #[test]
    fn bar_keeps_world_size_while_parent_scale_animates_from_zero() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, HealthBarPlugin));
        app.init_resource::<ZoomTier>();

        let kind = UnitKind::Hisser;
        let unit = app
            .world_mut()
            .spawn((
                UnitMesh,
                UnitType { kind },
                Owner { player_id: 1 },
                Health {
                    current: fixed_from_i32(50),
                    max: fixed_from_i32(100),
                },
                Transform::from_xyz(100.0, 50.0, 0.0).with_scale(Vec3::ZERO),
            ))
            .id();

        let expected = Vec2::new(bar_width_for_kind(kind), UNIT_BAR_HEIGHT);
        for scale in [0.0, 0.02, 0.3, unit_scale(kind), unit_scale(kind) * 1.02] {
            app.world_mut().get_mut::<Transform>(unit).unwrap().scale = Vec3::splat(scale);
            app.update();

            let bg = app
                .world_mut()
                .query_filtered::<Entity, With<HealthBarBg>>()
                .single(app.world())
                .unwrap();
            if scale == 0.0 {
                // A zero-scale parent draws nothing, bar included.
                assert_eq!(world_size(&app, bg), Vec2::ZERO);
                continue;
            }
            let size = world_size(&app, bg);
            assert!(
                (size - expected).abs().max_element() < 1e-3,
                "parent scale {scale}: bar is {size} in world space, expected {expected}"
            );
            let unit_pos = app
                .world()
                .get::<GlobalTransform>(unit)
                .unwrap()
                .translation();
            let bar_pos = app
                .world()
                .get::<GlobalTransform>(bg)
                .unwrap()
                .translation();
            let rise = bar_pos.y - unit_pos.y;
            let expected_rise = bar_layout(Some(&UnitType { kind }), None).y_offset;
            assert!(
                (rise - expected_rise).abs() < 1e-3,
                "parent scale {scale}: bar sits {rise} above the unit, expected {expected_rise}"
            );
        }
    }

    #[test]
    fn building_bar_ignores_building_art_scale() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, HealthBarPlugin));
        app.init_resource::<ZoomTier>();
        app.world_mut().spawn((
            BuildingMesh,
            Building {
                kind: BuildingKind::TheBox,
            },
            Owner { player_id: 1 },
            Health {
                current: fixed_from_i32(100),
                max: fixed_from_i32(100),
            },
            Transform::from_scale(Vec3::splat(0.1)),
        ));
        app.update();
        app.update();

        let bg = app
            .world_mut()
            .query_filtered::<Entity, With<HealthBarBg>>()
            .single(app.world())
            .unwrap();
        let size = world_size(&app, bg);
        assert!(
            (size - Vec2::new(30.0, BUILDING_BAR_HEIGHT))
                .abs()
                .max_element()
                < 1e-3
        );
    }

    #[test]
    fn fill_shrinks_from_the_right() {
        let parent = Transform::from_scale(Vec3::splat(0.25));
        let layout = BarLayout {
            width: 20.0,
            height: 3.0,
            y_offset: 10.0,
        };
        let fill = layout.width * 0.5;
        let local = fit_to_parent(&parent, Vec3::new((fill - layout.width) / 2.0, 10.0, FG_Z));
        let world = parent.mul_transform(local);
        // Fill is 10 wide and centred 5 left of the bar centre: left edges meet at -10.
        assert!((world.translation.x - (-5.0)).abs() < 1e-4);
        assert!((world.scale.x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn fit_cancels_parent_lean() {
        let parent =
            Transform::from_rotation(Quat::from_rotation_z(0.06)).with_scale(Vec3::splat(0.25));
        let world = parent.mul_transform(fit_to_parent(&parent, Vec3::new(0.0, 12.0, 0.0)));
        assert!(world.rotation.angle_between(Quat::IDENTITY) < 1e-4);
        assert!((world.translation - Vec3::new(0.0, 12.0, 0.0)).length() < 1e-3);
    }

    #[test]
    fn fill_color_endpoints() {
        let full = fill_color(1.0).to_srgba();
        let empty = fill_color(0.0).to_srgba();
        assert!(full.green > full.red, "full health is green");
        assert!(empty.red > empty.green, "empty health is red");
    }
}
