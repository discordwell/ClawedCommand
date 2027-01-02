//! Every order answers on the map: arrows close in on the place to go, a red
//! cross snaps onto the enemy to attack, and thin lines run from the selected
//! units to where they are headed.
//!
//! Orders need no call here. Whatever the player's mouse, keys or words push
//! into the [`CommandQueue`](cc_sim::resources::CommandQueue) is marked in the
//! same frame. To point at something that is no order ("the pond is here"),
//! write an [`OrderMark`].
//!
//! Claude's orders make the same marks, in its own colour and with its sign in
//! the middle. Nobody knows beforehand where to look for them: they stay longer,
//! a line runs to them from those who go, and the small map shows them too.

use bevy::prelude::*;

use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::components::{
    AttackMoveTarget, AttackTarget, ChasingTarget, Dead, MoveTarget, Owner, Path, Position,
    Selected,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::Fixed;
use cc_sim::resources::{MapResource, sent_by};

use crate::LOCAL_PLAYER;
use crate::input::pick::body_height;
use crate::orders_given::{Given, look_at_orders};
use crate::renderer::highlight::blink;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::minimap::{self, MinimapPings};
use crate::renderer::selection::CLAUDE;
use crate::renderer::tweens::TweenState;
use crate::renderer::units::ground_point;
use crate::renderer::zoom_lod;
use crate::setup::UnitMesh;

/// Ask for a mark on the map.
#[derive(Message, Clone, Copy, Debug)]
pub struct OrderMark {
    pub at: MarkAt,
    pub kind: MarkKind,
    pub whose: Whose,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    Player,
    /// Claude's, for those who stand around this place.
    Claude { from: Option<WorldPos> },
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

/// The place or thing an order is about, if it is about one.
fn mark_of(order: &GameCommand) -> Option<(MarkAt, MarkKind)> {
    let thing = |id: EntityId| Entity::try_from_bits(id.0).map(MarkAt::Thing);
    Some(match order {
        GameCommand::Move { target, .. } => (MarkAt::Ground(*target), MarkKind::Go),
        GameCommand::AttackMove { target, .. } => (MarkAt::Ground(*target), MarkKind::Attack),
        GameCommand::Attack { target, .. } => (thing(*target)?, MarkKind::Attack),
        GameCommand::GatherResource { deposit, .. } => (thing(*deposit)?, MarkKind::Work),
        GameCommand::Build { position, .. } => (MarkAt::Ground(*position), MarkKind::Work),
        GameCommand::SetRallyPoint { target, .. } => (MarkAt::Ground(*target), MarkKind::Work),
        GameCommand::ActivateAbility { target: AbilityTarget::Position(at), .. } => (MarkAt::Ground(*at), MarkKind::Work),
        GameCommand::ActivateAbility { target: AbilityTarget::Entity(foe), .. } => (thing(*foe)?, MarkKind::Attack),
        _ => return None,
    })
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
                    (mark_new_orders, spawn_marks, animate_marks).chain().after(look_at_orders),
                    draw_order_lines.run_if(zoom_lod::is_tactical),
                ),
            );
    }
}

fn mark_new_orders(
    mut given: MessageReader<Given>,
    mut marks: MessageWriter<OrderMark>,
    places: Query<&Position>,
) {
    for Given { order, .. } in given.read() {
        let whose = match order.source {
            CommandSource::PlayerInput | CommandSource::VoiceCommand => Whose::Player,
            CommandSource::AiAgent => Whose::Claude { from: middle_of(sent_by(&order.command), &places) },
            // Every few ticks another one: nobody could see the map for marks.
            CommandSource::Script => continue,
        };
        if let Some((at, kind)) = mark_of(&order.command) {
            marks.write(OrderMark { at, kind, whose });
        }
    }
}

fn middle_of(units: &[EntityId], places: &Query<&Position>) -> Option<WorldPos> {
    let at = units.iter().filter_map(|id| places.get(Entity::try_from_bits(id.0)?).ok());
    let (sum, count) = at.fold((Vec2::ZERO, 0), |(sum, n), p| {
        (sum + Vec2::new(p.world.x.to_num(), p.world.y.to_num()), n + 1)
    });
    let middle = sum / count.max(1) as f32;
    (count > 0).then(|| WorldPos::new(Fixed::from_num(middle.x), Fixed::from_num(middle.y)))
}

/// A mark on the map, closing in and fading.
#[derive(Component)]
struct Closing {
    age: f32,
    secs: f32,
    size: Vec2,
    color: Color,
    /// Where the line to it begins.
    from: Option<Vec2>,
}

const MARK_SECS: f32 = 0.6;
/// One looks for these first.
const CLAUDES_SECS: f32 = 2.2;
/// Over the fog: one may send units where one cannot see.
const MARK_Z: f32 = 150.0;
/// More marks than this at once say nothing.
const MAX_MARKS: usize = 24;
/// Claude's sign within its mark.
fn sign_color(there: f32) -> Color {
    CLAUDE.mix(&Color::WHITE, 0.7).with_alpha(there)
}

/// Claude may send everybody to a tile of their own. So near to each other, in
/// map pixels, its orders are one.
const ONE_PLACE: f32 = 90.0;

fn spawn_marks(
    mut commands: Commands,
    mut requests: MessageReader<OrderMark>,
    images: Res<MarkImages>,
    map: Res<MapResource>,
    things: Query<(&Position, Option<&TweenState>)>,
    present: Query<(&Closing, &Transform)>,
    mut pings: Option<ResMut<MinimapPings>>,
) {
    let mut room = MAX_MARKS.saturating_sub(present.iter().count());
    let mut claudes: Vec<Vec2> = present
        .iter()
        .filter(|(mark, _)| mark.color == CLAUDE && mark.age < MARK_SECS)
        .map(|(_, at)| at.translation.truncate())
        .collect();
    for request in requests.read() {
        if room == 0 {
            break;
        }
        let (tile, place, image, size) = match request.at {
            MarkAt::Ground(tile) => {
                let at = WorldPos::from_grid(tile);
                let size = if request.whose == Whose::Player { Vec2::new(76.0, 38.0) } else { Vec2::new(108.0, 54.0) };
                (at, ground_point(&map.map, at), &images.arrows, size)
            }
            MarkAt::Thing(entity) => {
                let Ok((pos, tween)) = things.get(entity) else {
                    continue;
                };
                if request.kind == MarkKind::Attack && request.whose == Whose::Player {
                    blink(&mut commands, entity);
                }
                let lift = tween.map_or(10.0, body_height);
                (
                    pos.world,
                    ground_point(&map.map, pos.world) + Vec3::Y * lift,
                    &images.cross,
                    Vec2::splat(tween.map_or(64.0, |t| t.size + 14.0)),
                )
            }
        };
        let (secs, color, from) = match request.whose {
            Whose::Player => (MARK_SECS, request.kind.color(), None),
            Whose::Claude { from } => {
                let here = place.truncate();
                if claudes.iter().any(|at| at.distance(here) < ONE_PLACE) {
                    continue;
                }
                claudes.push(here);
                if let Some(pings) = &mut pings {
                    pings.add(tile, minimap::CLAUDE);
                }
                (CLAUDES_SECS, CLAUDE, from.map(|from| ground_point(&map.map, from).truncate()))
            }
        };
        room -= 1;
        let mut mark = commands.spawn((
            Closing { age: 0.0, secs, size, color, from },
            Sprite {
                image: image.clone(),
                color,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(place.with_z(MARK_Z)),
        ));
        if color == CLAUDE {
            mark.with_child((
                Sprite {
                    image: images.paw.clone(),
                    color: sign_color(1.0),
                    custom_size: Some(Vec2::splat(26.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, 0.01),
            ));
        }
    }
}

fn animate_marks(
    mut commands: Commands,
    time: Res<Time>,
    mut gizmos: Gizmos<OrderLines>,
    mut marks: Query<(Entity, &mut Closing, &mut Sprite, &Transform, Option<&Children>)>,
    mut signs: Query<&mut Sprite, Without<Closing>>,
) {
    for (entity, mut mark, mut sprite, at, sign) in marks.iter_mut() {
        mark.age += time.delta_secs();
        if mark.age >= mark.secs {
            commands.entity(entity).despawn();
            continue;
        }
        // Close in fast, then stay and fade.
        let closed = 1.0 - (1.0 - (mark.age / (0.45 * MARK_SECS)).min(1.0)).powi(2);
        let there = ((mark.secs - mark.age) / (0.4 * MARK_SECS)).min(1.0);
        sprite.custom_size = Some(mark.size * (1.6 - 0.75 * closed));
        sprite.color = mark.color.with_alpha(there);
        for sign in sign.into_iter().flatten() {
            if let Ok(mut sign) = signs.get_mut(*sign) {
                sign.color = sign_color(there);
            }
        }
        if let Some(from) = mark.from {
            gizmos.line_2d(from, at.translation.truncate(), mark.color.with_alpha(0.8 * there));
        }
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
    use crate::orders_given::Looked;
    use cc_sim::resources::{CommandQueue, Holds};

    fn marks_after(orders: Vec<(Option<u8>, CommandSource, GameCommand)>) -> Vec<OrderMark> {
        let mut app = App::new();
        app.init_resource::<CommandQueue>()
            .init_resource::<Holds>()
            .init_resource::<Looked>()
            .add_message::<Given>()
            .add_message::<OrderMark>()
            .add_systems(Update, (look_at_orders, mark_new_orders).chain());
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
    fn mouse_words_and_claude_leave_marks_and_scripts_do_not() {
        let marks = marks_after(vec![
            (None, CommandSource::PlayerInput, go(1)),
            (Some(0), CommandSource::VoiceCommand, go(2)),
            (Some(0), CommandSource::AiAgent, go(3)),
            (Some(0), CommandSource::Script, go(4)),
            (Some(1), CommandSource::VoiceCommand, go(5)),
        ]);
        let tiles: Vec<(i32, bool)> = marks
            .iter()
            .filter_map(|m| match m.at {
                MarkAt::Ground(t) => Some((t.x, m.whose == Whose::Player)),
                MarkAt::Thing(_) => None,
            })
            .collect();
        assert_eq!(tiles, [(1, true), (2, true), (3, false)]);
    }
}
