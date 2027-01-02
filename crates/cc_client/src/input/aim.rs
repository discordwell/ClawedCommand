//! Aiming an ability that wants a place or an enemy: its button or key sets
//! [`InputMode::Aim`], the pointer shows who would do it and where
//! (`renderer::trick_view` draws [`Aimed`]), and a click or a tap orders it.

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, Aim, aim_of};
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilitySlots, Backdrop, Dead, HeroIdentity, Owner, Position, Selected, UnitType,
};
use cc_core::coords::WorldPos;
use cc_core::map::GameMap;
use cc_sim::campaign::state::Talk;
use cc_sim::resources::{CommandQueue, MapResource};
use cc_sim::tricks::fur_tiles;

use super::InputMode;
use super::pick::{body_height, oval};
use crate::audio::{PlaySound, Sound};
use crate::renderer::ground::relief::{pick, tile_at};
use crate::renderer::minimap::MinimapClickConsumed;
use crate::renderer::selection::{Side, side_of};
use crate::renderer::tweens::TweenState;
use crate::ui::kit::Fit;

/// What a click would order now, while somebody aims.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct Aimed(pub Option<Shot>);

#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub ability: AbilityId,
    pub caster: Entity,
    pub slot: u8,
    pub from: WorldPos,
    /// `None`: nothing there it could be done to.
    pub at: Option<(AbilityTarget, WorldPos)>,
}

/// So far around an enemy a click still means it, its own half size being 1.
const NEAR_ENOUGH: f32 = 2.4;

/// Whether a trick can be done at a place.
fn fits(ability: AbilityId, map: &GameMap, from: WorldPos, at: WorldPos) -> bool {
    let (here, there) = (from.nearest_tile(), at.nearest_tile());
    match ability {
        AbilityId::Hairball => !fur_tiles(map, here, there).is_empty(),
        AbilityId::BoobyTrap => map.is_passable(there),
        AbilityId::SonicBarrage => here != there,
        _ => map.in_bounds(there),
    }
}

#[allow(clippy::type_complexity)]
pub fn take_aim(
    mut mode: ResMut<InputMode>,
    mut aimed: ResMut<Aimed>,
    (window, mouse, fit): (Single<&Window>, Res<ButtonInput<MouseButton>>, Option<Res<Fit>>),
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    map: Res<MapResource>,
    casters: Query<(Entity, &UnitType, &Owner, &Position, &AbilitySlots), (With<Selected>, Without<Dead>)>,
    figures: Query<
        (Entity, &Transform, &Position, &Owner, &TweenState, &InheritedVisibility, Has<HeroIdentity>),
        (With<UnitType>, Without<Dead>, Without<Backdrop>),
    >,
) {
    let InputMode::Aim { kind, slot, ability } = *mode else {
        aimed.0 = None;
        return;
    };
    let (camera, view) = *camera;
    // A finger points only while it is down. Before, it was on the button.
    let down = mouse.any_pressed([MouseButton::Left]) || mouse.just_pressed(MouseButton::Left);
    let points = down || !fit.is_some_and(|f| f.fingers);
    let point = window.cursor_position().filter(|_| points).and_then(|cursor| camera.viewport_to_world_2d(view, cursor).ok());
    let mark = point.and_then(|point| match aim_of(ability) {
        Aim::Foe => figures
            .iter()
            .filter(|(_, _, _, owner, _, seen, hero)| {
                side_of(owner) == Side::Enemy && seen.get() && !(*hero && ability == AbilityId::Override)
            })
            .map(|(unit, feet, at, _, tween, ..)| {
                let middle = feet.translation.truncate() + Vec2::Y * body_height(tween);
                (oval(point, middle, Vec2::new(0.6, 0.75) * tween.size), unit, at.world)
            })
            .filter(|(far, ..)| *far < NEAR_ENOUGH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, unit, at)| (AbilityTarget::Entity(EntityId::from_entity(unit)), at)),
        _ => {
            let tile = tile_at(pick(&map.map, point));
            Some((AbilityTarget::Position(tile), WorldPos::from_grid(tile)))
        }
    });
    let goal = mark.map(|(_, at)| at);
    let caster = casters
        .iter()
        .filter(|(_, unit, owner, ..)| unit.kind == kind && side_of(owner) == Side::Mine)
        .filter_map(|(unit, _, _, at, slots)| {
            let ready = slots.slots.get(slot as usize)?.is_ready();
            let far = goal.map(|g| at.world.distance_squared(g)).unwrap_or_default();
            Some((!ready, far, unit, at.world))
        })
        .min_by_key(|(waits, far, unit, _)| (*waits, *far, *unit));
    // Nobody is left who could.
    let Some((false, _, caster, from)) = caster else {
        *mode = InputMode::Normal;
        aimed.0 = None;
        return;
    };
    let at = mark.filter(|(_, at)| aim_of(ability) == Aim::Foe || fits(ability, &map.map, from, *at));
    aimed.0 = Some(Shot { ability, caster, slot, from, at });
}

/// A click does it; with Shift one goes on aiming. A right click leaves it.
pub(super) fn shoot(
    mut mode: ResMut<InputMode>,
    aimed: Res<Aimed>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    hud: Query<&Interaction>,
    on_minimap: Res<MinimapClickConsumed>,
    talk: Option<Res<Talk>>,
    mut queue: ResMut<CommandQueue>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let (InputMode::Aim { .. }, Some(shot)) = (*mode, aimed.0) else { return };
    if talk.is_some_and(|t| t.holds) || mouse.just_pressed(MouseButton::Right) {
        *mode = InputMode::Normal;
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) || on_minimap.0 || hud.iter().any(|i| *i != Interaction::None) {
        return;
    }
    let Some((target, _)) = shot.at else {
        sounds.write(PlaySound::new(Sound::NotUnderstood));
        return;
    };
    queue.push(GameCommand::ActivateAbility { unit_id: EntityId::from_entity(shot.caster), slot: shot.slot, target });
    if !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        *mode = InputMode::Normal;
    }
}
