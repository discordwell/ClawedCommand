use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    Backdrop, BuildOrder, Building, CursorGridPos, Dead, HeroIdentity, Owner, Position, Producer, Researcher,
    ResourceDeposit, Selected, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_sim::campaign::barriers::Bars;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::resources::{CommandQueue, MapResource};

use crate::LOCAL_PLAYER;
use crate::renderer::ground::relief::{on_ground, pick, tile_at};
use crate::renderer::minimap::MinimapClickConsumed;

use super::pick::{Hovered, Target, body_height};
use crate::explore::pointer::Spot;
use super::{DoubleClickState, DragSelectState, InputMode, PlacementPreview};
use crate::renderer::camera::View;
use crate::renderer::selection::{Side, side_of};
use crate::ui::kit::Fit;
use crate::renderer::tweens::TweenState;
use crate::ui::goals::GoalLine;

/// Minimum drag distance (pixels) before box select activates.
const DRAG_THRESHOLD: f32 = 5.0;

/// Maximum time between clicks for double-click (seconds).
const DOUBLE_CLICK_WINDOW: f64 = 0.3;
/// A finger has farther to go than a mouse button.
const DOUBLE_TAP_WINDOW: f64 = 0.45;

/// Bundled mutable input state to stay under Bevy's 16-param limit.
#[derive(SystemParam)]
pub struct InputState<'w, 's> {
    hovered: Res<'w, Hovered>,
    /// Buttons and panels, which keep a press on them from the map.
    hud: Query<'w, 's, &'static Interaction>,
    cmd_queue: ResMut<'w, CommandQueue>,
    drag_state: ResMut<'w, DragSelectState>,
    input_mode: ResMut<'w, InputMode>,
    placement_preview: ResMut<'w, PlacementPreview>,
    dbl_click: ResMut<'w, DoubleClickState>,
    goal: Res<'w, GoalLine>,
    look_at: ResMut<'w, crate::yard_view::LookAt>,
    view: ResMut<'w, View>,
    talk: Option<Res<'w, Talk>>,
    /// Who is on the way to build something.
    builders: Query<'w, 's, (), With<BuildOrder>>,
    gates: Query<'w, 's, (), With<Bars>>,
    fit: Option<Res<'w, Fit>>,
    /// Who cannot be sent anywhere.
    lost: Query<'w, 's, (), Or<(With<Dead>, With<Load>)>>,
    /// Houses with something to order in them.
    works: Query<'w, 's, (), Or<(With<Producer>, With<Researcher>)>>,
    heroes: Query<'w, 's, (), With<HeroIdentity>>,
    standing: Query<'w, 's, (&'static Position, &'static Owner), (With<UnitType>, Without<Dead>, Without<Backdrop>)>,
    /// Who was picked when a finger opened a house. The next tap beside it
    /// closes the house and picks them again.
    before_house: Local<'s, Vec<EntityId>>,
}

/// The goal wants them at a house this near to its mark, in tiles.
const AT_THE_HOUSE: f32 = 5.0;
/// An enemy this near to a house is why one sends them there.
const AT_THE_DOOR: f32 = 7.0;

/// What a tap with a finger is.
#[derive(PartialEq)]
enum Tap {
    Picks,
    Sends,
    /// Nobody is picked and nobody could be meant but all of them.
    SendsAll,
}

pub fn handle_mouse_input(
    mouse_button: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    units: Query<
        (
            Entity,
            (&Transform, Option<&TweenState>),
            &Owner,
            Option<&Selected>,
            &UnitType,
        ),
        // Who is only there to be seen takes no orders, and who carries
        // something walks as the story says.
        (Without<Dead>, Without<Backdrop>, Without<cc_sim::campaign::junk::Load>),
    >,
    buildings_q: Query<(Entity, &Position, &Owner), With<Building>>,
    selected_buildings_q: Query<
        (Entity, &Owner, Option<&Producer>),
        (With<Building>, With<Selected>),
    >,
    deposits: Query<(Entity, &Position), With<ResourceDeposit>>,
    map_res: Res<MapResource>,
    mut state: InputState,
    minimap_consumed: Res<MinimapClickConsumed>,
    strait_consumed: Option<Res<crate::dream_strait::StraitMouseConsumed>>,
    restrictions: Option<Res<cc_sim::campaign::mutator_state::ControlRestrictions>>,
    campaign: Res<CampaignState>,
    explore: Option<ResMut<crate::explore::ExploreState>>,
) {
    // Gate: skip all mouse commands (except camera, handled separately) if restricted
    if restrictions
        .as_ref()
        .is_some_and(|r| !r.mouse_keyboard_enabled)
    {
        return;
    }

    // Block mouse input while prompt overlay is open
    if *state.input_mode == InputMode::Prompt {
        return;
    }

    // Skip if minimap consumed this click
    if minimap_consumed.0 {
        return;
    }

    // Skip if strait dream consumed this click
    if strait_consumed.as_ref().is_some_and(|s| s.0) {
        return;
    }

    let Some(cursor_pos) = window.cursor_position() else {
        state.placement_preview.grid_pos = None;
        return;
    };
    let (camera, camera_transform) = *camera_q;

    // Convert cursor to world coordinates via camera
    let Ok(world_pos) = camera.viewport_to_world_2d(camera_transform, cursor_pos) else {
        return;
    };

    // The arrow at the edge stands for the far place it points at.
    let builds = matches!(*state.input_mode, InputMode::BuildPlacement { .. });
    // A house goes there only when the goal asks for one there.
    let far = state.goal.beyond(cursor_pos).filter(|_| !builds || state.goal.site);
    let iso_world = far.unwrap_or_else(|| pick(&map_res.map, world_pos));
    let cursor_grid = tile_at(iso_world);

    // --- Explore scenes: a click walks the hero, with either button, since the missions
    // taught the right one; no RTS mouse at all ---
    if let Some(mut explore) = explore.filter(|e| e.is_scene) {
        let on_button = state.hud.iter().any(|i| *i != Interaction::None);
        let talks = state.talk.as_ref().is_some_and(|t| t.speaking);
        if on_button || talks || !explore.player_can_move() {
            return;
        }
        let spot = Spot { tile: cursor_grid, at: far.is_none().then_some(world_pos) };
        explore.pointer = Some(spot);
        if mouse_button.any_just_pressed([MouseButton::Left, MouseButton::Right]) {
            explore.clicked = Some(spot);
        }
        return;
    }

    // Dream missions without a scene (the Strait prelude) take no RTS mouse
    // input; the Strait itself consumes its clicks above.
    let is_dream = campaign.phase == CampaignPhase::InMission
        && campaign.current_mission.as_ref().is_some_and(|m| {
            m.mutators.iter().any(|mt| matches!(
                mt,
                cc_core::mutator::MissionMutator::DreamSequence { scene_type, .. }
                    if *scene_type != cc_core::mutator::DreamSceneType::Strait
            ))
        });
    if is_dream {
        return;
    }

    // A scene holds the fight, and with it who is selected.
    if state.talk.as_ref().is_some_and(|t| t.holds) {
        state.drag_state.start = None;
        state.drag_state.active = false;
        return;
    }

    let pressed = |button| mouse_button.just_pressed(button);
    if (pressed(MouseButton::Left) || pressed(MouseButton::Right))
        && state.hud.iter().any(|i| *i != Interaction::None)
    {
        return;
    }

    // Somebody aims (input::aim): this click is not for picking or sending.
    if matches!(*state.input_mode, InputMode::Aim { .. }) {
        state.drag_state.start = None;
        state.drag_state.active = false;
        return;
    }

    // --- BuildPlacement mode ---
    if let InputMode::BuildPlacement { kind } = *state.input_mode {
        let free = |at: GridPos| {
            map_res.map.is_passable(at)
                && !buildings_q.iter().any(|(_, pos, _)| pos.world.to_grid() == at)
                && !deposits.iter().any(|(_, pos)| pos.world.to_grid() == at)
        };
        // Where something stands already it goes as near to that as there is room:
        // the arrow of "another tower" points at the first one.
        let reach = if far.is_some() { 3 } else { 2 };
        let room = (-reach..=reach)
            .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
            .map(|(x, y)| (x * x + y * y, GridPos::new(cursor_grid.x + x, cursor_grid.y + y)))
            .filter(|(_, at)| free(*at))
            .min_by_key(|(away, at)| (*away, at.y, at.x));
        let valid = room.is_some();
        let cursor_grid = room.map_or(cursor_grid, |(_, at)| at);
        // Over a button nobody looks for a place.
        let looks = state.hud.iter().all(|i| *i == Interaction::None);
        state.placement_preview.grid_pos = looks.then_some(cursor_grid);
        state.placement_preview.valid = valid;

        if mouse_button.just_pressed(MouseButton::Left) && valid {
            // A selected worker before the others, a free one before who is on
            // the way to build already, and the nearest of them. Whoever else is
            // selected stays so.
            let site = on_ground(&map_res.map, WorldPos::from_grid(cursor_grid));
            let builder = units
                .iter()
                .filter(|(_, _, owner, _, unit)| owner.player_id == LOCAL_PLAYER && unit.kind.is_worker())
                .min_by_key(|(worker, (at, _), _, selected, _)| {
                    let away = at.translation.truncate().distance(site);
                    (state.builders.contains(*worker), selected.is_none(), away as i32)
                });
            if let Some((builder_entity, _, _, _, _)) = builder {
                state.cmd_queue.push(GameCommand::Build {
                    builder: EntityId(builder_entity.to_bits()),
                    building_kind: kind,
                    position: cursor_grid,
                });
            }
            *state.input_mode = InputMode::Normal;
            state.placement_preview.grid_pos = None;
            return;
        }

        if mouse_button.just_pressed(MouseButton::Right) {
            *state.input_mode = InputMode::Normal;
            state.placement_preview.grid_pos = None;
            return;
        }

        return;
    }

    // Clear placement preview when not in placement mode
    state.placement_preview.grid_pos = None;

    // By finger one's own are picked by a tap, and a tap anywhere else sends
    // who is picked: nobody looks for a second way to click.
    let fingers = state.fit.as_ref().is_some_and(|f| f.fingers);
    let on_arrow = state.goal.on_arrow(cursor_pos).filter(|_| fingers);
    // The arrow over a house that is to be opened is that house.
    let to_open = on_arrow.filter(|_| state.goal.house && far.is_none()).and_then(|mark| {
        let mut mine = buildings_q.iter().filter(|(_, _, o)| o.player_id == LOCAL_PLAYER);
        let (entity, ..) = mine.find(|(_, at, _)| at.world == mark)?;
        Some(Target { entity, side: Side::Mine, is_unit: false })
    });
    let on_arrow = on_arrow.filter(|_| !state.goal.house);
    let hovered = to_open.or(state.hovered.0);
    // An order to one's own house means the spot it stands on, and not the
    // ground behind its roof; where the goal wants them beside it, that.
    let own_house = hovered.filter(|t| !t.is_unit && t.side == Side::Mine && on_arrow.is_none());
    let own_house = own_house.and_then(|t| Some((t.entity, buildings_q.get(t.entity).ok()?.1)));
    let calls = state.goal.mark.filter(|_| !state.goal.site && !state.goal.house);
    let called_to = own_house.and_then(|(_, at)| calls.filter(|mark| world_dist(at, mark) < AT_THE_HOUSE));
    let iso_world = on_arrow.or(called_to).or(own_house.map(|(_, at)| at.world)).unwrap_or(iso_world);
    let tap = {
        let picked = units.iter().any(|(_, _, o, sel, _)| sel.is_some() && o.player_id == LOCAL_PLAYER);
        let house = selected_buildings_q.iter().any(|(_, o, _)| o.player_id == LOCAL_PLAYER);
        let builds = campaign.current_mission.as_ref().is_none_or(|m| !m.builds.is_empty());
        let sends = match (picked, house || builds) {
            (true, _) => Tap::Sends,
            (false, false) => Tap::SendsAll,
            (false, true) => Tap::Picks,
        };
        // Somebody is wanted there, or there is nothing to order in it.
        let only_a_place = own_house.is_some_and(|(house, at)| {
            let foe_near = || {
                let mut foes = state.standing.iter().filter(|(_, o)| side_of(o) == Side::Enemy);
                foes.any(|(foe, _)| world_dist(foe, &at.world) < AT_THE_DOOR)
            };
            !builds || !state.works.contains(house) || picked && (called_to.is_some() || foe_near())
        });
        match hovered.filter(|_| on_arrow.is_none()) {
            _ if !fingers => Tap::Picks,
            Some(own) if own.side == Side::Mine && !only_a_place => Tap::Picks,
            _ => sends,
        }
    };
    let mut tapped = false;

    // A click on the arrow at the edge goes and looks there, as one on the small map does.
    if let Some(there) = far.filter(|_| (!fingers || state.goal.house) && mouse_button.just_pressed(MouseButton::Left) && *state.input_mode == InputMode::Normal) {
        state.look_at.0 = Some(there);
        state.drag_state.start = None;
        return;
    }

    // --- Left click down: start drag ---
    if mouse_button.just_pressed(MouseButton::Left) {
        state.drag_state.start = Some(cursor_pos);
        state.drag_state.active = false;

        // In AttackMove mode, left-click issues attack-move and reverts
        if *state.input_mode == InputMode::AttackMove {
            let selected_ids: Vec<EntityId> = units
                .iter()
                .filter(|(_, _, _, sel, _)| sel.is_some())
                .map(|(entity, _, _, _, _)| EntityId(entity.to_bits()))
                .collect();
            if !selected_ids.is_empty() {
                // Birds sent to a gate would sit down beside it: it is meant, and not its place.
                let gate = hovered.filter(|t| t.side == Side::Enemy && state.gates.contains(t.entity));
                state.cmd_queue.push(match gate {
                    Some(gate) => GameCommand::Attack { unit_ids: selected_ids, target: EntityId(gate.entity.to_bits()) },
                    None => GameCommand::AttackMove { unit_ids: selected_ids, target: tile_at(iso_world) },
                });
            }
            *state.input_mode = InputMode::Normal;
            state.drag_state.start = None;
            return;
        }

        // In Move mode, left-click issues explicit move and reverts
        if *state.input_mode == InputMode::Move {
            let selected_ids: Vec<EntityId> = units
                .iter()
                .filter(|(_, _, _, sel, _)| sel.is_some())
                .map(|(entity, _, _, _, _)| EntityId(entity.to_bits()))
                .collect();
            if !selected_ids.is_empty() {
                let target = tile_at(iso_world);
                state.cmd_queue.push(GameCommand::Move {
                    unit_ids: selected_ids,
                    target,
                });
            }
            *state.input_mode = InputMode::Normal;
            state.drag_state.start = None;
            return;
        }
    }

    // --- Left click held: check drag threshold ---
    if mouse_button.pressed(MouseButton::Left)
        && let Some(start) = state.drag_state.start
    {
        let delta = cursor_pos - start;
        if delta.length() > DRAG_THRESHOLD {
            state.drag_state.active = true;
        }
    }

    // --- Left click released ---
    // Only a press that began on the map makes a click or a drag here; a
    // release after a press the HUD, minimap or a prompt took is not one.
    if mouse_button.just_released(MouseButton::Left) && state.drag_state.start.is_some() {
        let shift = keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight);

        if state.drag_state.active {
            // Box select: select all own units within the screen-space rectangle
            if let Some(start) = state.drag_state.start {
                let min_x = start.x.min(cursor_pos.x);
                let max_x = start.x.max(cursor_pos.x);
                let min_y = start.y.min(cursor_pos.y);
                let max_y = start.y.max(cursor_pos.y);

                let mut box_selected = Vec::new();
                for (entity, figure, owner, _, _) in units.iter() {
                    if owner.player_id != LOCAL_PLAYER {
                        continue;
                    }
                    let unit_screen = unit_to_viewport(figure, camera, camera_transform);
                    if let Some(sp) = unit_screen
                        && sp.x >= min_x
                        && sp.x <= max_x
                        && sp.y >= min_y
                        && sp.y <= max_y
                    {
                        box_selected.push(EntityId(entity.to_bits()));
                    }
                }
                // An empty box of a finger was no box.
                if !shift && !(fingers && box_selected.is_empty()) {
                    state.cmd_queue.push(GameCommand::Deselect);
                }
                if !box_selected.is_empty() {
                    state.cmd_queue.push(GameCommand::Select {
                        unit_ids: box_selected,
                    });
                }
            }
        } else if tap != Tap::Picks {
            tapped = true;
        } else {
            // Click select: whatever is under the pointer
            let clicked = hovered;
            let clicked_entity = clicked.map(|t| t.entity);
            // A hero is a cat of some kind inside, but nobody takes one for it.
            let hero = clicked_entity.is_some_and(|e| state.heroes.contains(e));
            let clicked_unit_kind = clicked_entity
                .and_then(|e| units.get(e).ok())
                .map(|(_, _, _, _, unit_type)| unit_type.kind);

            if let Some(entity) = clicked_entity {
                let now = time.elapsed_secs_f64();

                // Double-click detection: if same unit kind within window, select all of type
                if let Some(kind) = clicked_unit_kind {
                    if !hero
                        && state.dbl_click.last_click_kind == Some(kind)
                        && (now - state.dbl_click.last_click_time)
                            < if fingers { DOUBLE_TAP_WINDOW } else { DOUBLE_CLICK_WINDOW }
                    {
                        // Double-click: select all on-screen own units of this type
                        state.cmd_queue.push(GameCommand::Deselect);
                        let win_w = window.width();
                        let win_h = window.height();
                        let mut all_of_type = Vec::new();
                        for (e, figure, owner, _, ut) in units.iter() {
                            if owner.player_id != LOCAL_PLAYER || ut.kind != kind || state.heroes.contains(e) {
                                continue;
                            }
                            // Only units actually visible in the viewport
                            if let Some(vp) = unit_to_viewport(figure, camera, camera_transform)
                                && vp.x >= 0.0
                                && vp.x <= win_w
                                && vp.y >= 0.0
                                && vp.y <= win_h
                            {
                                all_of_type.push(EntityId(e.to_bits()));
                            }
                        }
                        if !all_of_type.is_empty() {
                            state.cmd_queue.push(GameCommand::Select {
                                unit_ids: all_of_type,
                            });
                        }
                        state.dbl_click.last_click_kind = None;
                        state.dbl_click.last_click_time = 0.0;
                    } else {
                        // Single click
                        state.dbl_click.last_click_time = now;
                        state.dbl_click.last_click_kind = Some(kind).filter(|_| !hero);

                        if !shift {
                            state.cmd_queue.push(GameCommand::Deselect);
                        }
                        state.cmd_queue.push(GameCommand::Select {
                            unit_ids: vec![EntityId(entity.to_bits())],
                        });
                    }
                } else {
                    // Clicked a building — no double-click behavior
                    state.dbl_click.last_click_kind = None;
                    remember_who_was_picked(&mut state.before_house, units.iter().filter(|u| fingers && u.3.is_some()).map(|u| u.0));
                    if !shift {
                        state.cmd_queue.push(GameCommand::Deselect);
                    }
                    state.cmd_queue.push(GameCommand::Select {
                        unit_ids: vec![EntityId(entity.to_bits())],
                    });
                }
            } else {
                state.dbl_click.last_click_kind = None;
                if !shift {
                    state.cmd_queue.push(GameCommand::Deselect);
                }
                // Beside an open house: it closes, and who was picked before is again.
                if fingers && selected_buildings_q.iter().any(|(_, o, _)| o.player_id == LOCAL_PLAYER) {
                    let mut back = std::mem::take(&mut *state.before_house);
                    back.retain(|id| {
                        let who = Entity::from_bits(id.0);
                        let mine = units.get(who).is_ok_and(|(_, _, o, ..)| o.player_id == LOCAL_PLAYER);
                        mine && !state.lost.contains(who)
                    });
                    if !back.is_empty() {
                        state.cmd_queue.push(GameCommand::Select { unit_ids: back });
                    }
                }
            }
        }

        // Reset drag state
        state.drag_state.start = None;
        state.drag_state.active = false;
    }

    // --- Right click, or a tap: smart command ---
    if mouse_button.just_pressed(MouseButton::Right) || tapped {
        // Cancel special modes on right-click
        if *state.input_mode != InputMode::Normal {
            *state.input_mode = InputMode::Normal;
            state.placement_preview.grid_pos = None;
            return;
        }

        // A finger that rests on one's own means it, and not the ground under it.
        let own = hovered.filter(|t| fingers && !tapped && t.side == Side::Mine && on_arrow.is_none());
        if let Some(own) = own {
            if !own.is_unit {
                remember_who_was_picked(&mut state.before_house, units.iter().filter(|u| u.3.is_some()).map(|u| u.0));
            }
            state.cmd_queue.push(GameCommand::Deselect);
            state.cmd_queue.push(GameCommand::Select { unit_ids: vec![EntityId(own.entity.to_bits())] });
            return;
        }

        let selected_ids: Vec<EntityId> = units
            .iter()
            .filter(|(_, _, _, sel, _)| sel.is_some())
            .map(|(entity, _, _, _, _)| EntityId(entity.to_bits()))
            .collect();

        let selected_ids = if selected_ids.is_empty() && tap == Tap::SendsAll {
            let mine = units.iter().filter(|(e, _, o, ..)| o.player_id == LOCAL_PLAYER && !state.lost.contains(*e));
            let all: Vec<EntityId> = mine.map(|(e, ..)| EntityId(e.to_bits())).collect();
            state.cmd_queue.push(GameCommand::Select { unit_ids: all.clone() });
            all
        } else {
            selected_ids
        };
        // The arrow leads on, so the view goes along.
        if on_arrow.is_some() && !selected_ids.is_empty() {
            *state.view = View::ComesAlong;
        }

        // If no units selected, check for building rally point
        if selected_ids.is_empty() {
            // Set rally point for selected producer buildings
            for (entity, owner, producer) in selected_buildings_q.iter() {
                if owner.player_id != LOCAL_PLAYER || producer.is_none() {
                    continue;
                }
                state.cmd_queue.push(GameCommand::SetRallyPoint {
                    building: EntityId(entity.to_bits()),
                    target: cursor_grid,
                });
            }
            return;
        }

        // Right-click on an enemy → Attack
        if let Some(enemy) = hovered.filter(|t| t.side == Side::Enemy && on_arrow.is_none()) {
            state.cmd_queue.push(GameCommand::Attack {
                unit_ids: selected_ids,
                target: EntityId(enemy.entity.to_bits()),
            });
            return;
        }

        // Check: right-click on resource deposit → GatherResource
        let mut clicked_deposit = None;
        let mut best_dist = f32::MAX;

        for (entity, pos) in deposits.iter() {
            let dist = world_dist(pos, &iso_world);
            if dist < 1.0 && dist < best_dist {
                best_dist = dist;
                clicked_deposit = Some(entity);
            }
        }

        // Who cannot carry anything walks there like to any other place.
        let hands = units
            .iter()
            .any(|(e, _, _, _, unit)| unit.kind.is_worker() && selected_ids.contains(&EntityId(e.to_bits())));
        if let Some(deposit) = clicked_deposit.filter(|_| hands) {
            state.cmd_queue.push(GameCommand::GatherResource {
                unit_ids: selected_ids,
                deposit: EntityId(deposit.to_bits()),
            });
            return;
        }

        // Default: right-click on ground → Move
        let target = tile_at(iso_world);
        state.cmd_queue.push(GameCommand::Move {
            unit_ids: selected_ids,
            target,
        });
    }
}

/// From one house to the next it stays who was picked before the first.
fn remember_who_was_picked(before: &mut Vec<EntityId>, picked: impl Iterator<Item = Entity>) {
    let picked: Vec<EntityId> = picked.map(EntityId::from_entity).collect();
    if !picked.is_empty() {
        *before = picked;
    }
}

/// Updates the shared CursorGridPos resource each frame.
///
/// Runs before voice systems so they can read the cursor position.
pub fn update_cursor_grid_pos(
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    map_res: Res<MapResource>,
    mut cursor_grid: ResMut<CursorGridPos>,
) {
    let Some(cursor_pos) = window.cursor_position() else {
        cursor_grid.pos = None;
        return;
    };
    let (camera, camera_transform) = *camera_q;
    let Ok(world_pos) = camera.viewport_to_world_2d(camera_transform, cursor_pos) else {
        cursor_grid.pos = None;
        return;
    };
    cursor_grid.pos = Some(tile_at(pick(&map_res.map, world_pos)));
}

/// Distance between a Position and a WorldPos in world units.
fn world_dist(pos: &Position, iso_world: &cc_core::coords::WorldPos) -> f32 {
    let ux: f32 = pos.world.x.to_num();
    let uy: f32 = pos.world.y.to_num();
    let iso_x: f32 = iso_world.x.to_num();
    let iso_y: f32 = iso_world.y.to_num();
    let dx = ux - iso_x;
    let dy = uy - iso_y;
    (dx * dx + dy * dy).sqrt()
}

/// Where the middle of a drawn unit is on the screen.
fn unit_to_viewport(
    (at, tween): (&Transform, Option<&TweenState>),
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Vec2> {
    let middle = at.translation + Vec3::Y * tween.map_or(0.0, body_height);
    camera.world_to_viewport(camera_transform, middle).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::{CameraProjection, RenderTargetInfo};
    use cc_core::building_stats::building_stats;
    use cc_core::components::{BuildingKind, UnitKind};
    use cc_core::hero::HeroId;

    /// Kelpie and two nuisances, and a pointer in the middle of the window.
    fn field() -> (App, [Entity; 3]) {
        let mut app = App::new();
        app.init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<CommandQueue>()
            .init_resource::<Hovered>()
            .init_resource::<DragSelectState>()
            .init_resource::<InputMode>()
            .init_resource::<PlacementPreview>()
            .init_resource::<DoubleClickState>()
            .init_resource::<GoalLine>()
            .init_resource::<crate::yard_view::LookAt>()
            .init_resource::<MinimapClickConsumed>()
            .init_resource::<View>()
            .init_resource::<CampaignState>()
            .insert_resource(MapResource { map: cc_core::map::GameMap::new(16, 16) })
            .add_systems(Update, handle_mouse_input);
        let mut window = Window::default();
        window.resolution.set(800.0, 600.0);
        window.set_cursor_position(Some(Vec2::new(400.0, 300.0)));
        app.world_mut().spawn(window);
        let mut lens = OrthographicProjection::default_2d();
        lens.update(800.0, 600.0);
        let mut camera = Camera::default();
        camera.computed.target_info = Some(RenderTargetInfo { physical_size: UVec2::new(800, 600), scale_factor: 1.0 });
        camera.computed.clip_from_view = lens.get_clip_from_view();
        let eye = Transform::from_xyz(0.0, -200.0, 0.0);
        app.world_mut().spawn((Camera2d, camera, eye, GlobalTransform::from(eye)));
        let mut unit = |x: f32| {
            let who = (UnitType { kind: UnitKind::Nuisance }, Owner { player_id: LOCAL_PLAYER });
            app.world_mut().spawn((who, Transform::from_xyz(x, -200.0, 0.0))).id()
        };
        let all = [unit(0.0), unit(60.0), unit(-60.0)];
        let kelpie = HeroIdentity { hero_id: HeroId::Kelpie, mission_critical: true };
        app.world_mut().entity_mut(all[0]).insert(kelpie);
        (app, all)
    }

    fn click(app: &mut App) -> Vec<GameCommand> {
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.release(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        let queue = &mut app.world_mut().resource_mut::<CommandQueue>().commands;
        std::mem::take(queue).into_iter().map(|q| q.command).collect()
    }

    /// Regression: the otter is a nuisance inside, and a double click on one
    /// took him along.
    #[test]
    fn a_double_click_on_a_nuisance_leaves_the_otter_out() {
        let (mut app, [_, one, other]) = field();
        app.insert_resource(Hovered(Some(Target { entity: one, side: Side::Mine, is_unit: true })));
        click(&mut app);
        let picked = click(&mut app);
        let Some(GameCommand::Select { unit_ids }) = picked.last() else { panic!("{picked:?}") };
        let mut picked: Vec<u64> = unit_ids.iter().map(|id| id.0).collect();
        picked.sort();
        let mut nuisances = vec![one.to_bits(), other.to_bits()];
        nuisances.sort();
        assert_eq!(picked, nuisances);
    }

    /// Regression: on a phone the first tap on the ground dropped the otter
    /// without a word, and then nothing did anything.
    #[test]
    fn a_tap_on_the_ground_sends_who_is_picked_and_drops_nobody() {
        let (mut app, [kelpie, ..]) = field();
        app.insert_resource(Fit { fingers: true, ..default() });
        app.world_mut().entity_mut(kelpie).insert(Selected);
        let orders = click(&mut app);
        assert!(
            matches!(orders.as_slice(), [GameCommand::Move { unit_ids, .. }] if unit_ids[0].0 == kelpie.to_bits()),
            "{orders:?}"
        );
    }

    /// A house of one's own under the finger, and two fighters picked.
    fn tap_a_house(kind: BuildingKind) -> (App, Entity, Vec<GameCommand>) {
        let (mut app, [_, one, other]) = field();
        app.insert_resource(Fit { fingers: true, ..default() });
        let at = Position { world: WorldPos::from_grid(GridPos::new(5, 5)) };
        let mut house = app.world_mut().spawn((Building { kind }, Owner { player_id: LOCAL_PLAYER }, at));
        if !building_stats(kind).can_produce.is_empty() {
            house.insert(Producer);
        }
        let house = house.id();
        for unit in [one, other] {
            app.world_mut().entity_mut(unit).insert(Selected);
        }
        app.insert_resource(Hovered(Some(Target { entity: house, side: Side::Mine, is_unit: false })));
        let orders = click(&mut app);
        (app, house, orders)
    }

    /// Regression: on a phone five cats were boxed and the house that stands on
    /// the pond was tapped. It was picked, the cats were not any more, and the
    /// pond was lost.
    #[test]
    fn a_tap_on_a_house_with_nothing_to_order_sends_the_cats_there() {
        let (_, _, orders) = tap_a_house(BuildingKind::FishMarket);
        let [GameCommand::Move { unit_ids, target }] = orders.as_slice() else { panic!("{orders:?}") };
        assert_eq!((unit_ids.len(), *target), (2, GridPos::new(5, 5)));
    }

    #[test]
    fn a_tap_beside_an_opened_house_picks_the_cats_again() {
        let (mut app, house, orders) = tap_a_house(BuildingKind::CatTree);
        assert!(
            matches!(orders.as_slice(), [GameCommand::Deselect, GameCommand::Select { unit_ids }] if unit_ids[0].0 == house.to_bits()),
            "{orders:?}"
        );
        let picked: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Selected>>().iter(app.world()).collect();
        for unit in picked {
            app.world_mut().entity_mut(unit).remove::<Selected>();
        }
        app.world_mut().entity_mut(house).insert(Selected);
        app.insert_resource(Hovered(None));
        let orders = click(&mut app);
        assert!(
            matches!(orders.as_slice(), [GameCommand::Deselect, GameCommand::Select { unit_ids }] if unit_ids.len() == 2),
            "{orders:?}"
        );
    }
}
