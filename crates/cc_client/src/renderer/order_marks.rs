//! Every order answers on the map: arrows close in on the place to go, a red
//! cross snaps onto the enemy to attack, and thin lines run from the selected
//! units to where they are headed.
//!
//! Orders need no call here. Whatever the player's mouse, keys or words push
//! into the [`CommandQueue`] is marked in the same frame. To point at
//! something that is no order ("the pond is here"), write an [`OrderMark`].

use bevy::prelude::*;

use cc_core::commands::{AbilityTarget, CommandSource, GameCommand};
use cc_core::components::{
    AttackMoveTarget, AttackTarget, ChasingTarget, Dead, MoveTarget, Owner, Path, Position,
    Selected,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_sim::resources::{CommandQueue, MapResource};

use crate::LOCAL_PLAYER;
use crate::input::pick::body_height;
use crate::renderer::highlight::blink;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::tweens::TweenState;
use crate::renderer::units::ground_point;
use crate::renderer::zoom_lod;
use crate::setup::UnitMesh;

/// Ask for a mark on the map.
#[derive(Message, Clone, Copy, Debug)]
pub struct OrderMark {
    pub at: MarkAt,
    pub kind: MarkKind,
}

#[derive(Clone, Copy, Debug)]
pub enum MarkAt {
    Ground(GridPos),
    /// A unit, building or deposit; units and buildings blink.
    Thing(Entity),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Go,
    Attack,
    /// Gather, build, rally: work to be done there.
    Work,
}

impl MarkKind {
    pub fn color(self) -> Color {
        match self {
            MarkKind::Go => Color::srgb(0.35, 1.0, 0.45),
            MarkKind::Attack => Color::srgb(1.0, 0.3, 0.22),
            MarkKind::Work => Color::srgb(1.0, 0.85, 0.3),
        }
    }
}

/// The mark an order leaves, if it is about a place or a thing.
fn mark_of(order: &GameCommand) -> Option<OrderMark> {
    let thing = |id: cc_core::commands::EntityId| Entity::try_from_bits(id.0).map(MarkAt::Thing);
    let (at, kind) = match order {
        GameCommand::Move { target, .. } => (MarkAt::Ground(*target), MarkKind::Go),
        GameCommand::AttackMove { target, .. } => (MarkAt::Ground(*target), MarkKind::Attack),
        GameCommand::Attack { target, .. } => (thing(*target)?, MarkKind::Attack),
        GameCommand::GatherResource { deposit, .. } => (thing(*deposit)?, MarkKind::Work),
        GameCommand::Build { position, .. } => (MarkAt::Ground(*position), MarkKind::Work),
        GameCommand::SetRallyPoint { target, .. } => (MarkAt::Ground(*target), MarkKind::Work),
        GameCommand::ActivateAbility { target: AbilityTarget::Position(at), .. } => (MarkAt::Ground(*at), MarkKind::Work),
        GameCommand::ActivateAbility { target: AbilityTarget::Entity(foe), .. } => (thing(*foe)?, MarkKind::Attack),
        _ => return None,
    };
    Some(OrderMark { at, kind })
}

pub struct OrderMarksPlugin;

impl Plugin for OrderMarksPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OrderMark>()
            .insert_gizmo_config(
                OrderLines,
                GizmoConfig {
                    line: GizmoLineConfig {
                        width: 2.5,
                        style: GizmoLineStyle::Dashed { gap_scale: 2.0, line_scale: 2.5 },
                        ..default()
                    },
                    ..default()
                },
            )
            .add_systems(
                Update,
                (
                    (mark_new_orders, spawn_marks, animate_marks)
                        .chain()
                        .after(crate::input::mouse::handle_mouse_input)
                        .after(crate::input::keyboard::handle_keyboard),
                    draw_order_lines.run_if(zoom_lod::is_tactical),
                ),
            );
    }
}

/// Look at what was pushed into the queue since the last frame. The
/// simulation empties the queue later, on its own clock.
fn mark_new_orders(
    queue: Res<CommandQueue>,
    mut seen: Local<u64>,
    mut marks: MessageWriter<OrderMark>,
) {
    let fresh = (queue.pushed.saturating_sub(*seen) as usize).min(queue.commands.len());
    *seen = queue.pushed;
    let mine = |player: Option<u8>| player.is_none_or(|p| p == LOCAL_PLAYER);
    for order in &queue.commands[queue.commands.len() - fresh..] {
        let from_player = matches!(
            order.source,
            CommandSource::PlayerInput | CommandSource::VoiceCommand
        );
        if from_player && mine(order.player_id)
            && let Some(mark) = mark_of(&order.command)
        {
            marks.write(mark);
        }
    }
}

/// A mark on the map, closing in and fading.
#[derive(Component)]
struct Closing {
    age: f32,
    size: Vec2,
    color: Color,
}

const MARK_SECS: f32 = 0.6;
/// Over the fog: one may send units where one cannot see.
const MARK_Z: f32 = 150.0;
/// More marks than this at once say nothing.
const MAX_MARKS: usize = 24;

fn spawn_marks(
    mut commands: Commands,
    mut requests: MessageReader<OrderMark>,
    images: Res<MarkImages>,
    map: Res<MapResource>,
    things: Query<(&Position, Option<&TweenState>)>,
    present: Query<(), With<Closing>>,
) {
    let mut room = MAX_MARKS.saturating_sub(present.iter().count());
    for request in requests.read() {
        if room == 0 {
            break;
        }
        room -= 1;
        let (place, image, size) = match request.at {
            MarkAt::Ground(tile) => (
                ground_point(&map.map, WorldPos::from_grid(tile)),
                &images.arrows,
                Vec2::new(76.0, 38.0),
            ),
            MarkAt::Thing(entity) => {
                let Ok((pos, tween)) = things.get(entity) else {
                    continue;
                };
                if request.kind == MarkKind::Attack {
                    blink(&mut commands, entity);
                }
                let lift = tween.map_or(10.0, body_height);
                (
                    ground_point(&map.map, pos.world) + Vec3::Y * lift,
                    &images.cross,
                    Vec2::splat(tween.map_or(64.0, |t| t.size + 14.0)),
                )
            }
        };
        let color = request.kind.color();
        commands.spawn((
            Closing { age: 0.0, size, color },
            Sprite {
                image: image.clone(),
                color,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(place.with_z(MARK_Z)),
        ));
    }
}

fn animate_marks(
    mut commands: Commands,
    time: Res<Time>,
    mut marks: Query<(Entity, &mut Closing, &mut Sprite)>,
) {
    for (entity, mut mark, mut sprite) in marks.iter_mut() {
        mark.age += time.delta_secs();
        let t = mark.age / MARK_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Close in fast, then stay and fade.
        let closed = 1.0 - (1.0 - (t / 0.45).min(1.0)).powi(2);
        sprite.custom_size = Some(mark.size * (1.6 - 0.75 * closed));
        sprite.color = mark.color.with_alpha(1.0 - ((t - 0.6) / 0.4).clamp(0.0, 1.0));
    }
}

/// Lines from selected units to where they go.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct OrderLines;

/// With more units than this on the way, each gets a straight line, not its
/// whole route.
const MAX_ROUTES: usize = 6;
const MAX_LINES: usize = 40;

fn draw_order_lines(
    mut gizmos: Gizmos<OrderLines>,
    map: Res<MapResource>,
    units: Query<
        (
            &Transform,
            &Owner,
            Option<&Path>,
            Option<&MoveTarget>,
            Option<&AttackTarget>,
            (Has<AttackMoveTarget>, Has<ChasingTarget>),
        ),
        (With<Selected>, With<UnitMesh>, Without<Dead>),
    >,
    places: Query<&Transform, (With<UnitMesh>, Without<Dead>)>,
) {
    let count = units.iter().count();
    for (at, owner, path, going, target, (sweeping, chasing)) in units.iter().take(MAX_LINES) {
        if owner.player_id != LOCAL_PLAYER {
            continue;
        }
        let from = at.translation.truncate();
        let foe = target
            .and_then(|t| Entity::try_from_bits(t.target.0))
            .and_then(|e| places.get(e).ok());
        if let Some(foe) = foe.filter(|_| chasing || going.is_some()) {
            let to = foe.translation.truncate();
            gizmos.line_2d(from, to, MarkKind::Attack.color().with_alpha(0.5));
            continue;
        }
        let kind = if sweeping { MarkKind::Attack } else { MarkKind::Go };
        let color = kind.color().with_alpha(0.5);
        let ground = |w: WorldPos| ground_point(&map.map, w).truncate();
        let route = path.map(|p| &p.waypoints).filter(|w| !w.is_empty());
        let end = match (route.and_then(|w| w.back()), going) {
            (Some(last), _) => ground(WorldPos::from_grid(*last)),
            (None, Some(next)) => ground(next.target),
            (None, None) => continue,
        };
        match route.filter(|_| count <= MAX_ROUTES) {
            Some(tiles) => {
                let points = tiles.iter().map(|t| ground(WorldPos::from_grid(*t)));
                gizmos.linestrip_2d(std::iter::once(from).chain(points), color);
            }
            None => {
                gizmos.line_2d(from, end, color);
            }
        }
        gizmos.ellipse_2d(end, Vec2::new(5.0, 2.5), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::commands::EntityId;

    fn marks_after(orders: Vec<(Option<u8>, CommandSource, GameCommand)>) -> Vec<OrderMark> {
        let mut app = App::new();
        app.init_resource::<CommandQueue>()
            .add_message::<OrderMark>()
            .add_systems(Update, mark_new_orders);
        for (player, source, order) in orders {
            let mut queue = app.world_mut().resource_mut::<CommandQueue>();
            queue.push_sourced(player, source, order);
        }
        // The queue is not emptied between frames; one order is one mark.
        app.update();
        app.update();
        let messages = app.world().resource::<Messages<OrderMark>>();
        messages.get_cursor().read(messages).copied().collect()
    }

    fn go(x: i32) -> GameCommand {
        GameCommand::Move { unit_ids: vec![EntityId(1)], target: GridPos::new(x, 2) }
    }

    #[test]
    fn mouse_and_words_leave_marks_and_scripts_do_not() {
        let marks = marks_after(vec![
            (None, CommandSource::PlayerInput, go(1)),
            (Some(0), CommandSource::VoiceCommand, go(2)),
            (Some(0), CommandSource::AiAgent, go(3)),
            (Some(1), CommandSource::VoiceCommand, go(4)),
        ]);
        let tiles: Vec<i32> = marks
            .iter()
            .filter_map(|m| match m.at {
                MarkAt::Ground(t) => Some(t.x),
                MarkAt::Thing(_) => None,
            })
            .collect();
        assert_eq!(tiles, [1, 2]);
    }
}
