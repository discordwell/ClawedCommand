use bevy::prelude::*;

<<<<<<< HEAD
use crate::renderer::props::Prop;

/// Zoom level-of-detail tier. Controls which visual elements are shown.
///
/// - **Tactical**: health bars, props, terrain borders, water animation, effects.
/// - **Strategic**: solid side-coloured rings under the units, small detail hidden.
=======
use crate::renderer::health_bars::{HealthBarBg, HealthBarFg};
use crate::renderer::selection::SelectionRing;
use crate::setup::UnitMesh;

/// Zoom level-of-detail tier. Controls which visual elements are shown.
///
/// - **Tactical**: Full sprites, health bars.
/// - **Strategic**: Simplified colored-dot icons, most detail hidden for readability.
>>>>>>> love
#[derive(Resource, PartialEq, Eq, Clone, Copy, Debug, Default)]
pub enum ZoomTier {
    #[default]
    Tactical,
    Strategic,
}

/// Threshold camera scale at which we switch TO Strategic view (zooming out).
const STRATEGIC_THRESHOLD: f32 = 2.4;
/// Threshold camera scale at which we switch BACK to Tactical view (zooming in).
/// Lower than STRATEGIC_THRESHOLD to prevent flickering near the boundary.
const TACTICAL_THRESHOLD: f32 = 2.2;

/// Run condition: returns true when the current zoom tier is Tactical.
pub fn is_tactical(tier: Res<ZoomTier>) -> bool {
    *tier == ZoomTier::Tactical
}

/// Reads camera orthographic scale and updates `ZoomTier` with hysteresis.
pub fn detect_zoom_tier(camera: Single<&Projection, With<Camera2d>>, mut tier: ResMut<ZoomTier>) {
    let Projection::Orthographic(ref ortho) = **camera else {
        return;
    };
    let scale = ortho.scale;

    match *tier {
        ZoomTier::Tactical => {
            if scale >= STRATEGIC_THRESHOLD {
                *tier = ZoomTier::Strategic;
            }
        }
        ZoomTier::Strategic => {
            if scale <= TACTICAL_THRESHOLD {
                *tier = ZoomTier::Tactical;
            }
        }
    }
}

<<<<<<< HEAD
/// Hide the trees and rocks from far away. Units, rings and bars look at the
/// tier themselves.
pub fn toggle_lod_visuals(tier: Res<ZoomTier>, mut props: Query<&mut Visibility, With<Prop>>) {
    let visibility = match *tier {
        ZoomTier::Strategic => Visibility::Hidden,
        ZoomTier::Tactical => Visibility::Inherited,
    };
    for mut vis in props.iter_mut() {
        *vis = visibility;
    }
=======
/// Toggles visibility of child visual elements when `ZoomTier` changes.
///
/// Parent entities (with UnitMesh + Sprite) stay `Visibility::Inherited` always so
/// children remain renderable. The parent sprite alpha is handled separately by
/// `render_selection_indicators` which checks ZoomTier when setting colors.
///
/// Uses `Has<T>` accessors instead of separate queries to avoid combinatorial
/// `Without<>` filters and simplify adding new child component types.
pub fn toggle_lod_visuals(
    tier: Res<ZoomTier>,
    unit_query: Query<&Children, With<UnitMesh>>,
    mut child_query: Query<(
        &mut Visibility,
        Has<StrategicIcon>,
        Has<HealthBarBg>,
        Has<HealthBarFg>,
        Has<SelectionRing>,
    )>,
) {
    let is_strategic = *tier == ZoomTier::Strategic;

    for children in unit_query.iter() {
        for child in children.iter() {
            if let Ok((mut vis, is_icon, is_hb_bg, is_hb_fg, is_ring)) = child_query.get_mut(child)
            {
                if is_icon {
                    *vis = if is_strategic {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                } else if is_hb_bg || is_hb_fg || is_ring {
                    *vis = if is_strategic {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    };
                }
            }
        }
    }

>>>>>>> love
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_tier_default_is_tactical() {
        assert_eq!(ZoomTier::default(), ZoomTier::Tactical);
    }

    #[test]
    fn hysteresis_constants_are_valid() {
        assert!(TACTICAL_THRESHOLD < STRATEGIC_THRESHOLD);
        assert!(TACTICAL_THRESHOLD > 0.0);
        assert!(STRATEGIC_THRESHOLD > 0.0);
    }

    #[test]
    fn hysteresis_gap_prevents_flicker() {
        let gap = STRATEGIC_THRESHOLD - TACTICAL_THRESHOLD;
        assert!(
            gap >= 0.1,
            "Hysteresis gap {gap} is too small, risk of flicker"
        );
    }

    #[test]
    fn zoom_tier_equality() {
        assert_eq!(ZoomTier::Tactical, ZoomTier::Tactical);
        assert_eq!(ZoomTier::Strategic, ZoomTier::Strategic);
        assert_ne!(ZoomTier::Tactical, ZoomTier::Strategic);
    }

    #[test]
    fn zoom_tier_copy_clone() {
        let tier = ZoomTier::Strategic;
        let copied = tier;
        let cloned = tier.clone();
        assert_eq!(tier, copied);
        assert_eq!(tier, cloned);
    }

    /// Simulate the hysteresis logic without Bevy ECS.
    fn simulate_tier_transition(current: ZoomTier, scale: f32) -> ZoomTier {
        match current {
            ZoomTier::Tactical => {
                if scale >= STRATEGIC_THRESHOLD {
                    ZoomTier::Strategic
                } else {
                    ZoomTier::Tactical
                }
            }
            ZoomTier::Strategic => {
                if scale <= TACTICAL_THRESHOLD {
                    ZoomTier::Tactical
                } else {
                    ZoomTier::Strategic
                }
            }
        }
    }

    #[test]
    fn tactical_to_strategic_at_threshold() {
        assert_eq!(
            simulate_tier_transition(ZoomTier::Tactical, STRATEGIC_THRESHOLD),
            ZoomTier::Strategic
        );
    }

    #[test]
    fn tactical_stays_below_threshold() {
        assert_eq!(
            simulate_tier_transition(ZoomTier::Tactical, STRATEGIC_THRESHOLD - 0.01),
            ZoomTier::Tactical
        );
    }

    #[test]
    fn strategic_to_tactical_at_threshold() {
        assert_eq!(
            simulate_tier_transition(ZoomTier::Strategic, TACTICAL_THRESHOLD),
            ZoomTier::Tactical
        );
    }

    #[test]
    fn strategic_stays_above_threshold() {
        assert_eq!(
            simulate_tier_transition(ZoomTier::Strategic, TACTICAL_THRESHOLD + 0.01),
            ZoomTier::Strategic
        );
    }

    #[test]
    fn hysteresis_prevents_flicker_in_gap() {
        let gap_scale = (TACTICAL_THRESHOLD + STRATEGIC_THRESHOLD) / 2.0;

        assert_eq!(
            simulate_tier_transition(ZoomTier::Tactical, gap_scale),
            ZoomTier::Tactical,
            "Scale {gap_scale} in hysteresis gap should not trigger Tactical->Strategic"
        );

        assert_eq!(
            simulate_tier_transition(ZoomTier::Strategic, gap_scale),
            ZoomTier::Strategic,
            "Scale {gap_scale} in hysteresis gap should not trigger Strategic->Tactical"
        );
    }

    #[test]
    fn full_zoom_cycle() {
        let mut tier = ZoomTier::Tactical;
        let middle = (TACTICAL_THRESHOLD + STRATEGIC_THRESHOLD) / 2.0;
        for (scale, expected) in [
            (1.0, ZoomTier::Tactical),
            (middle, ZoomTier::Tactical),
            (STRATEGIC_THRESHOLD, ZoomTier::Strategic),
            (middle, ZoomTier::Strategic),
            (TACTICAL_THRESHOLD, ZoomTier::Tactical),
        ] {
            tier = simulate_tier_transition(tier, scale);
            assert_eq!(tier, expected, "at {scale}");
        }
    }
}
