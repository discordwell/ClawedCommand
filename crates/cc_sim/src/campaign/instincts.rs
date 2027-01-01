//! What units do in a mission without being told: fight whatever comes near,
//! keep off each other's toes, get their breath back, hunt, keep a lookout.
//! In a skirmish only a group's elbow room applies, and only where somebody
//! watches: the balance harness knows none of this.

use bevy::prelude::*;
use std::collections::VecDeque;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AttackMoveTarget, AttackStats, AttackTarget, Backdrop, Building, ChasingTarget, Dead, Downed,
    Gathering, GroupPace, Health, HeroIdentity, HoldPosition, Look, MoveTarget, MovementSpeed, OutOfReach,
    Owner, Path, PatrolWaypoints, Position, StatModifiers, StationaryTimer, Swims, UnderWater, UnitKind,
    UnitType,
    WaveMember,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::mission::Errand;
use cc_core::math::{FIXED_ONE, FIXED_ZERO, Fixed};
use cc_core::terrain::{FLAG_LAVA, FactionId, TerrainType};

use crate::pathfinding;
use crate::resources::{CommandQueue, MapResource, SimClock};

use super::contacts::Unproven;
use super::junk::Load;
use super::levers::Lever;
use super::state::{CampaignPhase, CampaignState};
use super::thief::Flighty;
use super::water::OnFoot;
use super::wave_spawner::WaveTracker;

/// An idle unit goes for enemies this near (tiles).
const GUARD_RADIUS: i32 = 6;
/// But no further than so many steps.
const LONGEST_DETOUR: usize = 16;
/// So far away an enemy may stand whose shells are answered, in tiles.
const SHELLED_RADIUS: i32 = 12;
/// In a skirmish the army comes from this far when a house or a worker is hit.
const ALARM_RADIUS: i32 = 14;
/// Ticks without a scratch before the player's units start to recover, and
/// how much of their health comes back a tick.
const BREATHER_TICKS: u64 = 40;
const RECOVERY: f32 = 0.004;
/// Ticks in sight of a lookout before it gives the alarm.
pub const ALARM_TICKS: u32 = 18;
/// How near one must come to be seen among trees while standing still.
const HIDDEN_RADIUS: i32 = 1;
/// A group never goes slower than this (tiles a tick), so that one Chonk does
/// not make a march of every walk.
const SLOWEST_PACE: f32 = 0.11;
/// A hero with less health than this goes into a fight behind the others, when
/// there are so many of them: a little slower, and last into the charge.
const FRAIL: f32 = 250.0;
const COVER: usize = 4;
const BEHIND: f32 = 0.85;
const LAST_STEP: i32 = 2;
/// So near to its target (tiles) a group breaks step and charges.
const CHARGE_RADIUS: i32 = 4;
/// So many are sent at one picked enemy that this many blows of each fell it.
const BLOWS_TO_FELL: i32 = 2;
/// How long a fallen hero needs help, in ticks, how near a friend must stand
/// and an enemy must not (tiles), and how much health is back after it.
const HELP_TICKS: u32 = 40;
const HELP_RADIUS: i32 = 4;
const DANGER_RADIUS: i32 = 3;
const BACK_UP_HEALTH: f32 = 0.5;
/// Who reaches this far (tiles) is artillery.
const ARTILLERY_REACH: i32 = 8;
/// A badger who is dug in lets enemies come this near (tiles) before it leaves
/// its place, unless they hit somebody already. It takes this share of a blow.
const HOLD_RADIUS: i32 = 3;
const DUG_IN_SHARE: f32 = 0.7;
/// How long an enemy who was only knocked down lies there, in ticks. The second
/// time one stays down, or such a fight would never end.
const STUNNED_TICKS: u32 = 150;
/// The mission counter of alarms given.
const ALARMS: &str = "alarms";

/// Goes for the nearest enemy, again and again (`WaveAiBehavior::Hunt`).
#[derive(Component)]
pub struct Hunting;

/// Runs off the map (`Errand::Leave`).
#[derive(Component)]
pub struct Leaving;

/// Watches and calls the others instead of fighting (`EnemyWave::eyes`).
#[derive(Component, Debug)]
pub struct Lookout {
    /// How far it sees, in tiles.
    pub sight: u32,
    /// How long it has had somebody in sight, in ticks.
    pub noticed: u32,
}

/// An enemy who was knocked down once and came to.
#[derive(Component)]
pub struct Shaken;

/// Has stood for five seconds and sits deep in the ground now. Badgers only.
#[derive(Component)]
pub struct DugIn;

/// Who digs in: the badgers who fight.
pub fn digs_in(kind: UnitKind) -> bool {
    use UnitKind::*;
    matches!(kind, Ironhide | Cragback | Warden | Sapjaw | Wardenmother | Embermaw | Gutripper)
}

/// Badgers who stand for five seconds dig in: a blow does them less harm.
#[allow(clippy::type_complexity)]
pub fn dig_in_system(
    mut commands: Commands,
    badgers: Query<
        (Entity, &StationaryTimer, Has<DugIn>),
        (
            Changed<StationaryTimer>,
            With<UnitType>,
            Without<Dead>,
            Without<Downed>,
            Without<Backdrop>,
        ),
    >,
) {
    for (unit, timer, was) in badgers.iter() {
        if timer.dug_in && !was {
            commands.entity(unit).insert((
                DugIn,
                StatModifiers { damage_reduction: Fixed::from_num(DUG_IN_SHARE), ..default() },
            ));
        } else if was && !timer.dug_in {
            commands.entity(unit).remove::<(DugIn, StatModifiers)>();
        }
    }
}

/// When a unit was last hurt, and the health it had then.
#[derive(Component)]
pub struct Breather {
    since: u64,
    health: Fixed,
}

/// Where one of the player's stood before it went for somebody by itself. It
/// comes back here: an army stays where it was sent.
#[derive(Component)]
pub struct Post(GridPos);

/// Nobody runs after an enemy farther than this from their post, in tiles.
const LEASH: i32 = 9;

fn apart(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// Send a unit to a tile: fighting whatever it meets, or only running.
pub fn send(
    commands: &mut Commands,
    map: &GameMap,
    unit: Entity,
    from: GridPos,
    to: GridPos,
    player: u8,
    fight: bool,
) {
    send_as(commands, map, unit, from, to, FactionId::for_player(player), fight);
}

/// `send`, by the ways that are open to `walker`.
pub fn send_as(
    commands: &mut Commands,
    map: &GameMap,
    unit: Entity,
    from: GridPos,
    to: GridPos,
    walker: FactionId,
    fight: bool,
) {
    let mut unit = commands.entity(unit);
    unit.remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, PatrolWaypoints, HoldPosition)>();
    if fight {
        unit.insert(AttackMoveTarget { target: to });
    }
    if let Some(waypoints) = pathfinding::find_way(map, from, to, walker) {
        unit.insert(MoveTarget { target: WorldPos::from_grid(waypoints[0]) });
        unit.insert(Path { waypoints: VecDeque::from(waypoints) });
    }
}

pub(super) fn square(tiles: i32) -> Fixed {
    Fixed::from_num(tiles * tiles)
}

/// Units with nothing to do go for enemies near them. A lookout that has not
/// noticed anybody is left alone: whether to jump it is the player's call.
/// In a skirmish this is for the player's army only, the other one has an AI.
pub fn fight_back_system(
    mut commands: Commands,
    map: Res<MapResource>,
    campaign: Res<CampaignState>,
    idle: Query<
        (
            Entity,
            &Position,
            &Owner,
            Option<&AttackMoveTarget>,
            Has<PatrolWaypoints>,
            Has<MoveTarget>,
            Has<DugIn>,
            Has<Swims>,
            Option<&Post>,
            Has<Load>,
        ),
        (
            With<UnitType>,
            Without<Dead>,
            Without<AttackTarget>,
            Without<HoldPosition>,
            Without<Gathering>,
            Without<OutOfReach>,
            Without<Lookout>,
            Without<Downed>,
            Without<Leaving>,
            Without<Backdrop>,
            Without<UnderWater>,
        ),
    >,
    others: Query<
        (&Position, &Owner, Option<&Unproven>, Option<&AttackTarget>),
        (
            With<UnitType>,
            Without<Dead>,
            Without<Lookout>,
            Without<Downed>,
            Without<Backdrop>,
            Without<Flighty>,
            Without<UnderWater>,
        ),
    >,
    belongings: Query<(&Owner, Option<&UnitType>), (Or<(With<Building>, With<UnitType>)>, Without<Dead>)>,
) {
    let skirmish = campaign.phase == CampaignPhase::Inactive;
    let sneaks = campaign.current_mission.as_ref().is_some_and(|m| m.sneaks);
    // A house or a worker of the player's.
    let helpless = |target: EntityId| {
        let belongs = Entity::try_from_bits(target.0).and_then(|e| belongings.get(e).ok());
        belongs.is_some_and(|(o, unit)| o.player_id == 0 && unit.is_none_or(|u| u.kind.is_worker()))
    };
    for (unit, pos, owner, fighting, patrols, moving, dug_in, swims, post, carries) in idle.iter() {
        // Zip has other things to do.
        if carries && owner.player_id == 0 {
            continue;
        }
        let works = belongings.get(unit).is_ok_and(|(_, u)| u.is_some_and(|u| u.kind.is_worker()));
        if moving && !patrols || skirmish && (owner.player_id != 0 || works) {
            continue;
        }
        let here = pos.world.to_grid();
        let stays = (owner.player_id == 0).then(|| post.map_or(here, |p| p.0));
        let nearest = others
            .iter()
            .filter(|(_, o, c, _)| {
                o.player_id != owner.player_id && !c.is_some_and(|c| c.0.made_up)
            })
            .map(|(p, .., hits)| {
                // Guns from afar are answered by whom they shell.
                let shelled = owner.player_id == 0
                    && !dug_in
                    && hits.is_some_and(|a| a.target == EntityId::from_entity(unit));
                let alarm = skirmish && hits.is_some_and(|a| helpless(a.target));
                let guards = match (dug_in && hits.is_none(), shelled) {
                    _ if sneaks && owner.player_id == 0 && hits.is_none() => HIDDEN_RADIUS,
                    _ if alarm => ALARM_RADIUS,
                    (true, _) => HOLD_RADIUS,
                    (_, true) => SHELLED_RADIUS,
                    _ => GUARD_RADIUS,
                };
                (pos.world.distance_squared(p.world), p.world.to_grid(), guards)
            })
            .filter(|(d, at, guards)| {
                *d <= square(*guards) && stays.is_none_or(|post| apart(post, *at) <= LEASH.max(*guards))
            })
            .map(|(d, at, _)| (d, at))
            .min_by_key(|(d, _)| *d);
        match nearest {
            Some((_, at)) => {
                // Not through a hedge, and not all around the mountain.
                let (from, faction) = (pos.world.to_grid(), FactionId::of_walker(owner.player_id, swims));
                let way = pathfinding::find_path(&map.map, from, at, faction);
                let longest = if skirmish { LONGEST_DETOUR * 3 / 2 } else { LONGEST_DETOUR };
                if way.is_some_and(|w| w.len() <= longest) {
                    send_as(&mut commands, &map.map, unit, from, at, faction, true);
                    if let Some(stays) = stays {
                        commands.entity(unit).insert(Post(stays));
                    }
                } else if map.map.is_passable_for(at, faction) && map.map.is_passable_for(from, faction) {
                    commands.entity(unit).insert(OutOfReach { ticks: 30 });
                }
            }
            // There. Without this it would stay on the attack for ever and run
            // off after things far away.
            None if fighting.is_some_and(|goal| apart(here, goal.target) <= 4) => {
                commands.entity(unit).remove::<AttackMoveTarget>();
            }
            // On the way: `carry_on_system` sends it on.
            None if fighting.is_some() => {}
            None => {
                let Some(Post(back)) = post else {
                    continue;
                };
                commands.entity(unit).remove::<Post>();
                if apart(here, *back) > 2 {
                    let faction = FactionId::of_walker(owner.player_id, swims);
                    send_as(&mut commands, &map.map, unit, here, *back, faction, false);
                }
            }
        }
    }
}

/// Who attacks on the move steps straight up to a target that is within reach,
/// also when it stands behind a wall of rock or up on a ledge. Then it stays
/// where it is and shoots.
#[allow(clippy::type_complexity)]
pub fn no_step_through_rock_system(
    mut commands: Commands,
    map: Res<MapResource>,
    movers: Query<
        (Entity, &Position, &Owner, &MoveTarget, Has<Swims>),
        (With<AttackTarget>, Without<Path>, Without<Dead>),
    >,
) {
    for (unit, pos, owner, to, swims) in movers.iter() {
        let faction = FactionId::of_walker(owner.player_id, swims);
        let (x, y) = (to.target.x - pos.world.x, to.target.y - pos.world.y);
        let steps = (x.abs().max(y.abs()).to_num::<i32>() + 1) * 2;
        let mut last = pos.world.to_grid();
        let shut = (1..steps).any(|i| {
            let share = Fixed::from_num(i) / Fixed::from_num(steps);
            let at = WorldPos::new(pos.world.x + x * share, pos.world.y + y * share).to_grid();
            let from = std::mem::replace(&mut last, at);
            !map.map.is_passable_for(at, faction) || !map.map.can_move_between(from, at)
        });
        if shut {
            commands.entity(unit).remove::<(MoveTarget, ChasingTarget)>();
        }
    }
}

/// Artillery stands still as soon as the target is within reach. Without this a
/// Cragback sent at a tower walks on until it stands under it. Who shoots from
/// nearer still presses on, as act 1 was measured with.
pub fn stop_within_reach_system(
    mut commands: Commands,
    shooters: Query<
        (Entity, &Position, &AttackStats, &AttackTarget),
        (With<UnitType>, With<MoveTarget>, Without<Dead>),
    >,
    targets: Query<&Position>,
) {
    for (unit, pos, stats, target) in shooters.iter() {
        if stats.range < Fixed::from_num(ARTILLERY_REACH) {
            continue;
        }
        let Some(at) = Entity::try_from_bits(target.target.0).and_then(|e| targets.get(e).ok()) else {
            continue;
        };
        if pos.world.distance_squared(at.world) <= stats.range * stats.range {
            commands.entity(unit).remove::<(MoveTarget, Path, ChasingTarget)>();
        }
    }
}

/// Hunters without a target go for the nearest enemy unit or building.
pub fn hunt_system(
    mut commands: Commands,
    map: Res<MapResource>,
    hunters: Query<
        (Entity, &Position, &Owner, Has<Swims>),
        (
            With<Hunting>,
            Without<Dead>,
            Without<Downed>,
            Without<AttackTarget>,
            Without<MoveTarget>,
            Without<OutOfReach>,
        ),
    >,
    prey: Query<
        (&Position, &Owner),
        (
            Or<(With<UnitType>, With<Building>)>,
            Without<Lever>,
            Without<Dead>,
            Without<Downed>,
            Without<Backdrop>,
            Without<UnderWater>,
        ),
    >,
) {
    for (unit, pos, owner, swims) in hunters.iter() {
        let nearest = prey
            .iter()
            .filter(|(_, o)| o.player_id != owner.player_id)
            .map(|(p, _)| (pos.world.distance_squared(p.world), p.world.to_grid()))
            .min_by_key(|(d, _)| *d);
        if let Some((_, at)) = nearest {
            let (from, walker) = (pos.world.to_grid(), FactionId::of_walker(owner.player_id, swims));
            send_as(&mut commands, &map.map, unit, from, at, walker, true);
            // Behind a shut door they come up to it, and look again in a while.
            if pathfinding::find_way_up_to(&map.map, from, at, walker).is_none() {
                commands.entity(unit).insert(OutOfReach { ticks: 50 });
            }
        }
    }
}

/// Who leaves is gone once the way is done.
pub fn leave_system(
    mut commands: Commands,
    mut waves: ResMut<WaveTracker>,
    leaving: Query<
        (Entity, &WaveMember),
        (With<Leaving>, Without<MoveTarget>, Without<Dead>),
    >,
) {
    for (unit, member) in leaving.iter() {
        if let Some((_, alive)) = waves.waves.get_mut(&member.wave_id) {
            *alive = alive.saturating_sub(1);
        }
        commands.entity(unit).despawn();
    }
}

/// `SendWave` orders of this tick.
pub fn wave_order_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut campaign: ResMut<CampaignState>,
    members: Query<(Entity, &WaveMember, &Position, &Owner, Has<Swims>, Option<&Look>), Without<Dead>>,
) {
    if campaign.wave_orders.is_empty() {
        return;
    }
    for order in std::mem::take(&mut campaign.wave_orders) {
        for (unit, member, pos, owner, swims, look) in members.iter() {
            if member.wave_id == order.wave {
                commands.entity(unit).remove::<(Hunting, Lookout)>();
                let from = pos.world.to_grid();
                let fight = order.how == Errand::Fight;
                let walker = FactionId::of_walker(owner.player_id, swims);
                send_as(&mut commands, &map.map, unit, from, order.to, walker, fight);
                match order.how {
                    Errand::Fight => commands.entity(unit).insert(Hunting),
                    // Somebody with a name has a part to play later.
                    Errand::Leave if matches!(look, Some(Look::Hero(_))) => {
                        let safe = StatModifiers { invulnerable: true, cannot_attack: true, ..default() };
                        commands.entity(unit).remove::<DugIn>().insert((Leaving, safe));
                        continue;
                    }
                    Errand::Leave => commands.entity(unit).insert(Leaving),
                    Errand::Run => continue,
                };
            }
        }
    }
}

/// Lookouts notice the player's units in their sight, and after a moment give
/// the alarm: one alarm a wave, and all of the wave hunts. Among trees and
/// standing still nobody is seen from afar.
pub fn lookout_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut campaign: ResMut<CampaignState>,
    mut lookouts: Query<(Entity, &Position, &Owner, &WaveMember, &mut Lookout), Without<Dead>>,
    others: Query<
        (&Position, &Owner, Has<MoveTarget>, Has<AttackTarget>),
        (With<UnitType>, Without<Dead>, Without<UnderWater>),
    >,
) {
    let mut alarmed: Vec<String> = Vec::new();
    for (_, pos, owner, member, mut lookout) in lookouts.iter_mut() {
        let seen = others.iter().any(|(p, o, moving, fighting)| {
            let trees = map.map.terrain_at(p.world.to_grid()) == Some(TerrainType::Forest);
            let sight = if trees && !moving && !fighting {
                HIDDEN_RADIUS
            } else {
                lookout.sight as i32
            };
            o.player_id != owner.player_id
                && pos.world.distance_squared(p.world) <= square(sight)
        });
        let noticed = if seen { lookout.noticed + 1 } else { lookout.noticed.saturating_sub(1) };
        if noticed != lookout.noticed {
            lookout.noticed = noticed;
        }
        if noticed >= ALARM_TICKS && !alarmed.contains(&member.wave_id) {
            alarmed.push(member.wave_id.clone());
        }
    }
    for wave in alarmed {
        *campaign.counters.entry(ALARMS.into()).or_insert(0) += 1;
        for (unit, _, _, member, _) in lookouts.iter() {
            if member.wave_id == wave {
                commands
                    .entity(unit)
                    .remove::<(Lookout, PatrolWaypoints, MoveTarget, Path, HoldPosition)>()
                    .insert(Hunting);
            }
        }
    }
}

/// A group sent to one tile goes there together and stands around it, not on
/// it: an order to many becomes one order each, with a tile of their own near
/// the place. Whoever goes together goes at the pace of the slowest.
pub fn spread_orders_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut queue: ResMut<CommandQueue>,
    speeds: Query<&MovementSpeed>,
    fighters: Query<(&Position, &AttackStats)>,
    // Everybody goes for a building: half of a crowd sent at one door must not
    // end up at the next.
    targets: Query<(&Position, &Health), Without<Building>>,
    swimmers: Query<(), With<Swims>>,
    heroes: Query<&Health, With<HeroIdentity>>,
) {
    let entity = |id: &EntityId| Entity::from_bits(id.0);
    let frail = |id: &EntityId| heroes.get(entity(id)).is_ok_and(|h| h.max < Fixed::from_num(FRAIL));
    for mut order in std::mem::take(&mut queue.commands) {
        let all_swim = order
            .command
            .unit_ids()
            .is_some_and(|ids| ids.iter().all(|id| swimmers.contains(entity(id))));
        let walker = FactionId::of_walker(order.player_id.unwrap_or(0), all_swim);
        if let GameCommand::Move { target, .. } | GameCommand::AttackMove { target, .. } =
            &mut order.command
        {
            *target = open_tile_near(&map.map, *target, walker);
        }
        let Some(ids) = order.command.unit_ids().cloned() else {
            queue.commands.push(order);
            continue;
        };
        let pace = match order.command {
            GameCommand::Move { .. } | GameCommand::AttackMove { .. } | GameCommand::Attack { .. }
                if ids.len() > 1 =>
            {
                let speeds = ids.iter().filter_map(|id| speeds.get(entity(id)).ok());
                speeds.map(|s| s.speed).min().map(|s| s.max(Fixed::from_num(SLOWEST_PACE)))
            }
            _ => None,
        };
        let to_a_fight = matches!(order.command, GameCommand::AttackMove { .. } | GameCommand::Attack { .. });
        let covered = to_a_fight && ids.iter().filter(|id| !frail(id)).count() >= COVER;
        if !matches!(order.command, GameCommand::Select { .. }) {
            for id in &ids {
                let Ok(mut unit) = commands.get_entity(entity(id)) else {
                    continue;
                };
                unit.remove::<Post>();
                match pace {
                    Some(pace) if covered && frail(id) => unit.insert((GroupPace(pace * Fixed::from_num(BEHIND)), Behind)),
                    Some(pace) => unit.insert(GroupPace(pace)).remove::<Behind>(),
                    None => unit.remove::<(GroupPace, Behind)>(),
                };
                // Who swims stays with those who cannot, or they meet the enemy alone.
                if pace.is_some() && !all_swim && swimmers.contains(entity(id)) {
                    unit.insert(OnFoot);
                } else {
                    unit.remove::<OnFoot>();
                }
            }
        }
        let target = match order.command {
            GameCommand::Move { target, .. } | GameCommand::AttackMove { target, .. }
                if ids.len() > 1 =>
            {
                target
            }
            // As many as it takes go for the one that was picked. The others
            // fight what is around it, or a whole army would run after one
            // mouse while the rest of them bite.
            GameCommand::Attack { target, .. }
                if ids.len() > 1 && order.player_id.unwrap_or(0) == 0 =>
            {
                if let Ok((at, health)) = targets.get(entity(&target)) {
                    let mut near: Vec<(Fixed, Fixed, EntityId)> = ids
                        .iter()
                        .filter_map(|id| {
                            let (pos, stats) = fighters.get(entity(id)).ok()?;
                            Some((pos.world.distance_squared(at.world), stats.damage, *id))
                        })
                        .collect();
                    near.sort_by_key(|(distance, _, id)| (*distance, id.0));
                    let mut enough = FIXED_ZERO;
                    let (mut hunters, mut others) = (Vec::new(), Vec::new());
                    for (_, damage, id) in near {
                        let list = if enough < health.current { &mut hunters } else { &mut others };
                        list.push(id);
                        enough += damage * Fixed::from_num(BLOWS_TO_FELL);
                    }
                    let mut push = |command| {
                        queue.push_sourced(order.player_id, order.source, command);
                    };
                    push(GameCommand::Attack { unit_ids: hunters, target });
                    if !others.is_empty() {
                        let target = at.world.to_grid();
                        push(GameCommand::AttackMove { unit_ids: others, target });
                    }
                } else {
                    queue.commands.push(order);
                }
                continue;
            }
            _ => {
                queue.commands.push(order);
                continue;
            }
        };
        for (id, target) in ids.iter().zip(tiles_around(&map.map, target, ids.len(), walker)) {
            let unit_ids = vec![*id];
            let command = match order.command {
                GameCommand::AttackMove { .. } => GameCommand::AttackMove { unit_ids, target },
                _ => GameCommand::Move { unit_ids, target },
            };
            queue.push_sourced(order.player_id, order.source, command);
        }
    }
}

/// Goes into the fight behind the others.
#[derive(Component)]
pub struct Behind;

/// A group breaks up when it is near its target or its way is done.
pub fn break_step_system(
    mut commands: Commands,
    marching: Query<
        (Entity, &Position, Option<&AttackTarget>, Has<MoveTarget>, Has<Behind>),
        With<GroupPace>,
    >,
    positions: Query<&Position>,
) {
    for (unit, pos, target, moving, behind) in marching.iter() {
        let charge = if behind { LAST_STEP } else { CHARGE_RADIUS };
        let there = target
            .and_then(|t| positions.get(Entity::from_bits(t.target.0)).ok())
            .map(|p| pos.world.distance_squared(p.world) <= square(charge));
        if there.unwrap_or(!moving) {
            commands.entity(unit).remove::<(GroupPace, Behind)>();
        }
    }
}

/// A hero of the player's does not die of the last blow, but falls and takes no
/// more part. In a mission with `captives` nobody dies of it. Runs before the
/// cleanup, which would count a fallen one as dead.
pub fn hero_falls_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    mut units: Query<
        (Entity, &Owner, &mut Health, Has<Downed>, Has<HeroIdentity>, Has<Shaken>, Has<Backdrop>),
        (With<UnitType>, Without<Dead>),
    >,
) {
    if units.iter().all(|(_, _, h, ..)| h.current > FIXED_ZERO) {
        return;
    }
    let captives = campaign.current_mission.as_ref().is_some_and(|m| m.captives);
    // Who falls just now is no help, and neither is who only watches.
    let helped = units
        .iter()
        .any(|(_, o, h, down, .., watches)| {
            o.player_id == 0 && !down && !watches && h.current > FIXED_ZERO
        });
    for (unit, owner, mut health, down, hero, shaken, _) in units.iter_mut() {
        if health.current > FIXED_ZERO {
            continue;
        }
        let mine = owner.player_id == 0;
        let falls = captives || mine && hero;
        if !falls || mine && !helped {
            continue; // Nobody is left to help.
        }
        health.current = FIXED_ONE;
        if down {
            continue; // A shot that was still in the air.
        }
        commands
            .entity(unit)
            .insert((
                Downed {
                    help_needed: match (mine, shaken) {
                        (true, _) => HELP_TICKS,
                        (false, false) => STUNNED_TICKS,
                        (false, true) => u32::MAX,
                    },
                },
                StatModifiers {
                    invulnerable: true,
                    immobilized: true,
                    cannot_attack: true,
                    ..Default::default()
                },
            ))
            .remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, MoveTarget, Path, DugIn)>();
    }
}

/// A fallen hero gets up once a friend has stood by for a while and no enemy
/// did. When nobody is left who could, the hero is dead after all. Enemies who
/// were only knocked down come to by themselves.
pub fn hero_gets_up_system(
    mut commands: Commands,
    map: Res<MapResource>,
    campaign: Res<CampaignState>,
    mut fallen: Query<(Entity, &Position, &Owner, &mut Health, &mut Downed), Without<Dead>>,
    others: Query<
        (&Position, &Owner),
        (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>),
    >,
) {
    for (hero, pos, owner, mut health, mut downed) in fallen.iter_mut() {
        let near = |player: bool, tiles: i32| {
            others.iter().any(|(p, o)| {
                (o.player_id == 0) == player
                    && pos.world.distance_squared(p.world) <= square(tiles)
            })
        };
        let mine = owner.player_id == 0;
        // It is won: nobody says the last words lying there.
        if mine && campaign.won_at.is_some() {
            downed.help_needed = 1;
        }
        // Nobody can stand by in the fire either.
        let burns = map.map.get(pos.world.to_grid()).is_some_and(|t| t.dynamic_flags & FLAG_LAVA != 0);
        if mine && (burns || !others.iter().any(|(_, o)| o.player_id == 0)) {
            health.current = FIXED_ZERO;
        } else if !mine
            || campaign.won_at.is_some()
            || near(true, HELP_RADIUS) && !near(false, DANGER_RADIUS)
        {
            downed.help_needed = downed.help_needed.saturating_sub(1);
            if downed.help_needed > 0 {
                continue;
            }
            health.current = health.max * Fixed::from_num(BACK_UP_HEALTH);
        } else {
            continue;
        }
        commands.entity(hero).remove::<(Downed, StatModifiers)>();
        if !mine {
            commands.entity(hero).insert(Shaken);
        }
    }
}

/// Where a click on rock or deep water sends somebody: the nearest tile one can
/// stand on. Without it such a click does nothing at all.
pub(super) fn open_tile_near(map: &GameMap, at: GridPos, walker: FactionId) -> GridPos {
    if map.is_passable_for(at, walker) {
        return at;
    }
    let reach = -5..=5;
    reach
        .clone()
        .flat_map(|dy| reach.clone().map(move |dx| GridPos::new(at.x + dx, at.y + dy)))
        .filter(|tile| map.is_passable_for(*tile, walker))
        .min_by_key(|tile| (tile.x - at.x).pow(2) + (tile.y - at.y).pow(2))
        .unwrap_or(at)
}

/// `n` tiles one can walk to from `middle`, nearest first. Where there are too
/// few, the middle takes the rest. Who is sent into deep water is to be under:
/// then they are all deep.
fn tiles_around(map: &GameMap, middle: GridPos, n: usize, walker: FactionId) -> Vec<GridPos> {
    let deep = |at: GridPos| map.terrain_at(at) == Some(TerrainType::Water);
    let mut found = vec![middle];
    let mut next = 0;
    while found.len() < n && next < found.len() && next < 200 {
        let from = found[next];
        next += 1;
        for tile in map.neighbors_for_faction(from, walker) {
            let fits = map.can_move_between(from, tile) && (deep(tile) || !deep(middle));
            if found.len() < n && !found.contains(&tile) && fits {
                found.push(tile);
            }
        }
    }
    found.resize(n, middle);
    found
}

/// The player's units recover once nobody has hurt them for a while.
pub fn recover_system(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut mine: Query<
        (Entity, &Owner, &mut Health, Option<&mut Breather>),
        (With<UnitType>, Without<Dead>, Without<Downed>),
    >,
) {
    for (unit, owner, mut health, breather) in mine.iter_mut() {
        if owner.player_id != 0 {
            continue;
        }
        let Some(mut breather) = breather else {
            commands.entity(unit).insert(Breather { since: clock.tick, health: health.current });
            continue;
        };
        if health.current < breather.health {
            breather.since = clock.tick;
        } else if health.current < health.max && clock.tick >= breather.since + BREATHER_TICKS {
            health.current =
                (health.current + health.max * Fixed::from_num(RECOVERY)).min(health.max);
        }
        breather.health = health.current;
    }
}
