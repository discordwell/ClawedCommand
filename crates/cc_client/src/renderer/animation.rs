use bevy::prelude::*;

use cc_core::components::{AttackStats, Dead, Velocity};
use cc_core::math::FIXED_ZERO;

use crate::renderer::unit_art::UnitArt;
use crate::setup::UnitMesh;

/// Current animation state for a unit, derived from sim state each frame.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AnimState {
    #[default]
    Idle,
    Walk,
    Attack,
}

/// Previous animation state — used to detect transitions and swap sheets.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PrevAnimState(pub AnimState);

/// Frame range for the current animation within the sprite sheet.
#[derive(Component, Clone, Copy, Debug)]
pub struct AnimIndices {
    pub first: usize,
    pub last: usize,
}

impl Default for AnimIndices {
    fn default() -> Self {
        Self { first: 0, last: 3 }
    }
}

/// Timer driving animation frame advancement.
#[derive(Component, Deref, DerefMut)]
pub struct AnimTimer(pub Timer);

impl Default for AnimTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(0.5, TimerMode::Repeating))
    }
}

/// Frame rates per animation state.
const IDLE_FRAME_SECS: f32 = 0.5;
const WALK_FRAME_SECS: f32 = 0.15;
const ATTACK_FRAME_SECS: f32 = 0.1;

/// How long a blow shows, in simulation ticks.
const ATTACK_TICKS: u32 = 3;

fn frame_duration(state: AnimState) -> f32 {
    match state {
        AnimState::Idle => IDLE_FRAME_SECS,
        AnimState::Walk => WALK_FRAME_SECS,
        AnimState::Attack => ATTACK_FRAME_SECS,
    }
}

/// Derive animation state from sim components.
/// - Attacking for the first ticks after a blow
/// - Walking if velocity is nonzero
/// - Idle otherwise
pub fn derive_anim_state(
    mut query: Query<(&Velocity, &AttackStats, &mut AnimState), (With<UnitMesh>, Without<Dead>)>,
) {
    for (vel, attack_stats, mut anim_state) in query.iter_mut() {
        let new_state = if attack_stats.cooldown_remaining > 0
            && attack_stats.cooldown_remaining >= attack_stats.attack_speed.saturating_sub(ATTACK_TICKS)
        {
            AnimState::Attack
        } else if vel.dx != FIXED_ZERO || vel.dy != FIXED_ZERO {
            AnimState::Walk
        } else {
            AnimState::Idle
        };

        if *anim_state != new_state {
            *anim_state = new_state;
        }
    }
}

/// Advance animation frames, and change to the sheet of a new state. A unit
/// without a sheet for it keeps its idle picture; the tweens move that.
pub fn advance_animation(
    time: Res<Time>,
    mut query: Query<
        (
            &UnitArt,
            &AnimState,
            &mut PrevAnimState,
            &mut AnimIndices,
            &mut AnimTimer,
            &mut Sprite,
        ),
        With<UnitMesh>,
    >,
) {
    for (art, state, mut prev_state, mut indices, mut timer, mut sprite) in query.iter_mut() {
        if prev_state.0 != *state {
            prev_state.0 = *state;
            timer.set_duration(std::time::Duration::from_secs_f32(frame_duration(*state)));
            timer.reset();

            let sheet = match state {
                AnimState::Walk => art.walk.as_ref(),
                AnimState::Attack => art.attack.as_ref(),
                AnimState::Idle => None,
            };
            if let Some((image, layout)) = sheet {
                sprite.image = image.clone();
                sprite.texture_atlas = Some(TextureAtlas {
                    layout: layout.clone(),
                    // The damage is done when the state begins, so a blow
                    // starts at the strike; frame 0 draws back for it.
                    index: usize::from(*state == AnimState::Attack),
                });
                *indices = AnimIndices::default();
            } else {
                sprite.image = art.idle.clone();
                sprite.texture_atlas = None;
            }
        }

        timer.tick(time.delta());
        if timer.just_finished()
            && let Some(ref mut atlas) = sprite.texture_atlas
        {
            // A walk goes round; a blow is struck once and held.
            if atlas.index < indices.last {
                atlas.index += 1;
            } else if *state != AnimState::Attack {
                atlas.index = indices.first;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anim_state_default_is_idle() {
        assert_eq!(AnimState::default(), AnimState::Idle);
    }

    #[test]
    fn prev_anim_state_default_is_idle() {
        assert_eq!(PrevAnimState::default().0, AnimState::Idle);
    }

    #[test]
    fn anim_indices_default_range() {
        let indices = AnimIndices::default();
        assert_eq!(indices.first, 0);
        assert_eq!(indices.last, 3);
    }

    #[test]
    fn frame_durations_are_ordered() {
        assert!(frame_duration(AnimState::Attack) < frame_duration(AnimState::Walk));
        assert!(frame_duration(AnimState::Walk) < frame_duration(AnimState::Idle));
    }

    #[test]
    fn frame_durations_are_positive() {
        assert!(frame_duration(AnimState::Idle) > 0.0);
        assert!(frame_duration(AnimState::Walk) > 0.0);
        assert!(frame_duration(AnimState::Attack) > 0.0);
    }

    #[test]
    fn anim_state_equality() {
        assert_eq!(AnimState::Idle, AnimState::Idle);
        assert_eq!(AnimState::Walk, AnimState::Walk);
        assert_eq!(AnimState::Attack, AnimState::Attack);
        assert_ne!(AnimState::Idle, AnimState::Walk);
        assert_ne!(AnimState::Walk, AnimState::Attack);
    }

    #[test]
    fn idle_frame_duration_500ms() {
        assert!((frame_duration(AnimState::Idle) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn walk_frame_duration_150ms() {
        assert!((frame_duration(AnimState::Walk) - 0.15).abs() < f32::EPSILON);
    }

    #[test]
    fn attack_frame_duration_100ms() {
        assert!((frame_duration(AnimState::Attack) - 0.1).abs() < f32::EPSILON);
    }
}
