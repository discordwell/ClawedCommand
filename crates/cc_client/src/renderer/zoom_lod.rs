use bevy::prelude::*;

use crate::renderer::props::Prop;

/// Zoom level-of-detail tier. Controls which visual elements are shown.
///
/// - **Tactical**: health bars, props, terrain borders, water animation, effects.
/// - **Strategic**: solid side-coloured rings under the units, small detail hidden.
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
