//! What units do in a mission without being told: fight whatever comes near,
//! keep off each other's toes, get their breath back, hunt, keep a lookout.
//! In a skirmish only a group's elbow room applies, and only where somebody
//! watches: the balance harness knows none of this.

use bevy::prelude::*;
use std::collections::VecDeque;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AbilityErrand, AttackMoveTarget, AttackStats, AttackTarget, Backdrop, Born, Building, ChasingTarget, Dead, Downed,
    Gathering, GroupPace, Health, HeroIdentity, HoldPosition, Look, MoveTarget, MovementSpeed, OutOfReach,
    Owner, Path, PatrolWaypoints, Position, StatModifiers, StationaryTimer, Swims, UnderWater, UnitKind,
    UnitType,
    WaveMember,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::hero_name;
use cc_core::map::GameMap;
use cc_core::mission::Errand;
use cc_core::math::{FIXED_ONE, FIXED_ZERO, Fixed};
use cc_core::terrain::{FLAG_LAVA, FactionId, TerrainType};
use cc_core::unit_stats::base_stats;

use crate::pathfinding;
use crate::resources::{CommandQueue, MapResource, SimClock};

use super::contacts::Unproven;
use super::front::{Marcher, Marches, OnAMarch, THICK};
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
/// The army comes from this far when a house or a worker is hit: in a skirmish,
/// and in a mission, where one may be left to them as a bait.
const ALARM_RADIUS: i32 = 14;
/// In a skirmish the army counts who is there before it runs out: everybody this
/// near (tiles), friends and enemies, by what they cost, and a tower for so much.
const COUNTED_RADIUS: i32 = 11;
const TOWER_WORTH: u32 = 250;
/// It goes out at no more than one and a half times itself (3 for 2). Against
/// more it stays where it was put until they are `HOLD_RADIUS` near.
const DARES: (u32, u32) = (3, 2);
/// Who stands this near to a friend who fights comes along, and looks so much
/// farther: nobody goes alone.
const BESIDE: i32 = 5;
const WITH_A_FRIEND: i32 = 10;
const EARSHOT: i32 = 10;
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
pub(super) const FRAIL: f32 = 250.0;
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

impl DugIn {
    pub fn modifiers() -> StatModifiers {
        StatModifiers { damage_reduction: Fixed::from_num(DUG_IN_SHARE), ..default() }
    }
}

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
            commands.entity(unit).insert((DugIn, DugIn::modifiers()));
        } else if was && !timer.dug_in {
            commands.entity(unit).remove::<DugIn>().insert(StatModifiers::default());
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
/// Nor farther than this where one has to keep quiet: the next patrol is near.
const QUIET_LEASH: i32 = 5;

pub(super) fn apart(a: GridPos, b: GridPos) -> i32 {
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

/// A fighter or a tower in a skirmish.
struct Armed {
    at: GridPos,
    ours: bool,
    /// What it costs.
    worth: u32,
    fights: bool,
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
            Option<&AttackStats>,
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
            (Without<UnderWater>, Without<AbilityErrand>),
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
    fighters: Query<(&Position, &Owner, &UnitType, Has<AttackTarget>), Without<Dead>>,
    towers: Query<(&Position, &Owner), (With<Building>, With<AttackStats>, Without<Dead>)>,
) {
    let skirmish = campaign.phase == CampaignPhase::Inactive;
    let sneaks = campaign.current_mission.as_ref().is_some_and(|m| m.sneaks);
    // A house or a worker of the player's.
    let helpless = |target: EntityId| {
        let belongs = Entity::try_from_bits(target.0).and_then(|e| belongings.get(e).ok());
        belongs.is_some_and(|(o, unit)| o.player_id == 0 && unit.is_none_or(|u| u.kind.is_worker()))
    };
    let fighters = fighters.iter().filter(|(_, _, u, _)| skirmish && !u.kind.is_worker());
    let fighters = fighters.map(|(at, o, u, fights)| (at, o, base_stats(u.kind).food_cost, fights));
    let towers = towers.iter().map(|(at, o)| (at, o, TOWER_WORTH, false));
    let armed: Vec<Armed> = fighters
        .chain(towers)
        .map(|(at, o, worth, fights)| Armed { at: at.world.to_grid(), ours: o.player_id == 0, worth, fights })
        .collect();
    // Who shoots at a house in a mission is fought by whoever stands near. With
    // nobody near, all who hear the house go: an owl once took an hour over
    // the Core Tap while a ring of badgers sat behind it and waited.
    let unseen = |at: WorldPos| {
        let mut mine = others.iter().filter(|(_, o, ..)| o.player_id == 0);
        !mine.any(|(p, ..)| p.world.distance_squared(at) <= square(GUARD_RADIUS))
    };
    for (unit, pos, owner, fighting, patrols, moving, dug_in, swims, post, carries, stats) in idle.iter() {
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
        let worth = |ours: bool| -> u32 {
            let near = armed.iter().filter(|a| a.ours == ours && apart(a.at, here) <= COUNTED_RADIUS);
            near.map(|a| a.worth).sum()
        };
        let too_many = skirmish && worth(false) * DARES.1 > worth(true) * DARES.0;
        let friend_fights = armed.iter().any(|a| a.ours && a.fights && apart(a.at, here) <= BESIDE);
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
                let alarm = owner.player_id == 0
                    && hits.is_some_and(|a| helpless(a.target))
                    && (skirmish || unseen(p.world));
                let guards = match (dug_in && hits.is_none(), shelled) {
                    _ if sneaks && owner.player_id == 0 && hits.is_none() => HIDDEN_RADIUS,
                    _ if friend_fights && hits.is_some() => WITH_A_FRIEND,
                    _ if too_many => if alarm { GUARD_RADIUS } else { HOLD_RADIUS },
                    _ if alarm => if skirmish { ALARM_RADIUS } else { EARSHOT },
                    (true, _) => HOLD_RADIUS,
                    (_, true) => SHELLED_RADIUS,
                    _ => GUARD_RADIUS,
                };
                (pos.world.distance_squared(p.world), p.world.to_grid(), guards)
            })
            .filter(|(d, at, guards)| {
                let leash = if sneaks { QUIET_LEASH } else { LEASH.max(*guards) };
                *d <= square(*guards) && stays.is_none_or(|post| apart(post, *at) <= leash)
            })
            .map(|(d, at, _)| (d, at))
            .min_by_key(|(d, at)| (*d, at.x, at.y));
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
                    continue;
                }
                // Who spits comes up to what is in the way, a wall of fur say,
                // and spits over it.
                let hand = Fixed::from_num(BITTEN_RADIUS)..Fixed::from_num(ARTILLERY_REACH);
                let spits = !skirmish && owner.player_id == 0 && stats.is_some_and(|s| hand.contains(&s.range));
                let up = spits.then(|| pathfinding::find_way(&map.map, from, at, faction)).flatten();
                let up = up.filter(|w| w.len() <= longest).and_then(|w| w.last().copied()).filter(|end| *end != from);
                if let Some(up) = up {
                    send_as(&mut commands, &map.map, unit, from, up, faction, true);
                    commands.entity(unit).insert(Post(stays.unwrap_or(from)));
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

/// In a skirmish, and where one sneaks, nobody of the player's who went for
/// somebody by itself runs after them far: one by one they would end in the arms
/// of the others.
#[allow(clippy::type_complexity)]
pub fn come_back_system(
    mut commands: Commands,
    map: Res<MapResource>,
    campaign: Res<CampaignState>,
    chasing: Query<(Entity, &Position, &Owner, &Post), (With<ChasingTarget>, Without<Dead>)>,
) {
    let leash = match &campaign.current_mission {
        Some(mission) if campaign.phase == CampaignPhase::InMission => {
            if !mission.sneaks {
                return;
            }
            QUIET_LEASH
        }
        _ => LEASH,
    };
    for (unit, pos, owner, Post(back)) in chasing.iter() {
        let here = pos.world.to_grid();
        if apart(here, *back) > leash {
            commands.entity(unit).remove::<Post>();
            send(&mut commands, &map.map, unit, here, *back, owner.player_id, false);
        }
    }
}

/// An enemy this near (tiles) bites, or is about to.
const BITTEN_RADIUS: i32 = 2;

/// The house somebody was clawing at before an enemy came too near.
#[derive(Component)]
pub struct Interrupted(EntityId);

/// Who of the player's claws at a house and gets an enemy at the throat turns
/// round first, and goes back to the house after. Without it a whole army told
/// to smash a tunnel lets itself be eaten beside it.
#[allow(clippy::type_complexity)]
pub fn turn_round_system(
    mut commands: Commands,
    mut clawing: Query<
        (Entity, &Position, &Owner, &AttackStats, Option<&mut AttackTarget>, Option<&Interrupted>),
        (
            With<UnitType>,
            Without<Dead>,
            Without<Downed>,
            Without<Backdrop>,
            Without<HoldPosition>,
            Without<AbilityErrand>,
        ),
    >,
    // A tower that shoots is a fighter like any other.
    houses: Query<Entity, (With<Building>, Without<AttackStats>, Without<Dead>)>,
    foes: Query<
        (Entity, &Position, &Owner, Option<&StatModifiers>, &Born),
        (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>, Without<Lookout>, Without<Unproven>),
    >,
) {
    let house = |id: EntityId| Entity::try_from_bits(id.0).is_some_and(|e| houses.contains(e));
    for (unit, pos, owner, stats, target, interrupted) in clawing.iter_mut() {
        let at_house = target.as_ref().is_some_and(|t| house(t.target));
        if owner.player_id != 0 || !at_house && (interrupted.is_none() || target.is_some()) {
            continue;
        }
        // Who spits from afar need not wait until they are close.
        let far = stats.range < Fixed::from_num(ARTILLERY_REACH);
        let reach = if far { stats.range.max(Fixed::from_num(BITTEN_RADIUS)) } else { Fixed::from_num(BITTEN_RADIUS) };
        let biter = foes
            .iter()
            .filter(|(_, _, o, mods, _)| o.player_id != 0 && !mods.is_some_and(|m| m.invulnerable))
            .map(|(e, p, .., born)| (pos.world.distance_squared(p.world), e, born))
            .filter(|(d, ..)| *d <= reach * reach)
            .min_by_key(|(d, _, born)| (*d, *born));
        let back = interrupted.map(|i| i.0).filter(|id| house(*id));
        let next = match (biter, back) {
            (Some((_, foe, _)), _) => EntityId::from_entity(foe),
            (None, Some(back)) if target.as_ref().is_none_or(|t| t.target != back) => back,
            _ => {
                if interrupted.is_some() {
                    commands.entity(unit).remove::<Interrupted>();
                }
                continue;
            }
        };
        let mut unit = commands.entity(unit);
        // On an attack-move it goes on by itself.
        if let Some(target) = target.filter(|_| biter.is_some() && interrupted.is_none()) {
            unit.insert(Interrupted(target.target));
        }
        unit.remove::<(ChasingTarget, MoveTarget, Path)>().insert(AttackTarget { target: next });
    }
}

/// Enemies this near to where a crowd is sent, in tiles, and in steps.
const AMONG_THEM: i32 = 5;
const STEPS_TO_THEM: usize = 8;

/// A crowd sent to a place where enemies stand goes there with its claws out,
/// also by a plain click on the ground. Who is sent away from them walks, and
/// nobody attacks what is only to be looked down on.
pub fn sent_among_foes_system(
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    mut queue: ResMut<CommandQueue>,
    places: Query<&Position, Without<Dead>>,
    foes: Query<
        (&Position, &Owner),
        (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>, Without<Lookout>, Without<Unproven>),
    >,
) {
    let quiet = campaign.current_mission.as_ref().is_some_and(|m| m.sneaks || m.swim);
    if quiet || queue.commands.is_empty() {
        return;
    }
    let foes: Vec<GridPos> = foes.iter().filter(|(_, o)| o.player_id != 0).map(|(p, _)| p.world.to_grid()).collect();
    let nearest = |at: GridPos| foes.iter().map(|foe| apart(*foe, at)).min().unwrap_or(i32::MAX);
    let reaches = |at: GridPos| {
        foes.iter().filter(|foe| apart(**foe, at) <= AMONG_THEM).any(|foe| {
            let way = pathfinding::find_path(&map.map, at, *foe, FactionId::for_player(0));
            way.is_some_and(|w| w.len() <= STEPS_TO_THEM)
        })
    };
    for order in queue.commands.iter_mut().filter(|o| o.player_id.unwrap_or(0) == 0) {
        let GameCommand::Move { unit_ids, target } = &order.command else {
            continue;
        };
        if unit_ids.len() < 2 || nearest(*target) > AMONG_THEM {
            continue;
        }
        let mine = unit_ids.iter().filter_map(|id| places.get(Entity::try_from_bits(id.0)?).ok());
        let now = mine.map(|p| nearest(p.world.to_grid())).min().unwrap_or(i32::MAX);
        if nearest(*target) <= now.saturating_add(1) && reaches(*target) {
            order.command = GameCommand::AttackMove { unit_ids: unit_ids.clone(), target: *target };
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
    targets: Query<&Position, Without<Dead>>,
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
            .min_by_key(|(d, at)| (*d, at.x, at.y));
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
    members: Query<(Entity, &WaveMember, &Position, &Owner, Has<Swims>, Option<&Look>, Has<Backdrop>, &Born), Without<Dead>>,
) {
    if campaign.wave_orders.is_empty() {
        return;
    }
    for order in std::mem::take(&mut campaign.wave_orders) {
        // Nobody keeps apart who is only looked at: each gets a tile of their own.
        let crowd = members.iter().filter(|(_, m, .., watches, _)| *watches && m.wave_id == order.wave).count();
        let mut tiles = tiles_around(&map.map, order.to, crowd, FactionId::for_player(1)).into_iter();
        for (unit, member, pos, owner, swims, look, watches, _) in members.iter().sort::<&Born>() {
            if member.wave_id == order.wave {
                commands.entity(unit).remove::<(Hunting, Lookout)>();
                let from = pos.world.to_grid();
                let fight = order.how == Errand::Fight;
                let walker = FactionId::of_walker(owner.player_id, swims);
                let to = if watches { tiles.next() } else { None }.unwrap_or(order.to);
                send_as(&mut commands, &map.map, unit, from, to, walker, fight);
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
    speeds: Query<&MovementSpeed, Without<Dead>>,
    fighters: Query<(&Position, &AttackStats, &Born), Without<Dead>>,
    // Everybody goes for a building: half of a crowd sent at one door must not
    // end up at the next.
    targets: Query<(&Position, &Health), (Without<Building>, Without<Dead>)>,
    swimmers: Query<(), With<Swims>>,
    heroes: Query<&Health, (With<HeroIdentity>, Without<Dead>)>,
    marches: Res<Marches>,
    marchers: Query<&Marcher, Without<Dead>>,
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
                let marcher = ids.iter().find_map(|id| marchers.get(entity(id)).ok());
                let least = marcher.and_then(|m| marches.slowest(m)).unwrap_or(SLOWEST_PACE);
                let speeds = ids.iter().filter_map(|id| speeds.get(entity(id)).ok());
                speeds.map(|s| s.speed).min().map(|s| s.max(Fixed::from_num(least)))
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
                unit.remove::<(Post, Interrupted)>();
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
                    let mut near: Vec<(Fixed, Born, Fixed, EntityId)> = ids
                        .iter()
                        .filter_map(|id| {
                            let (pos, stats, born) = fighters.get(entity(id)).ok()?;
                            Some((pos.world.distance_squared(at.world), *born, stats.damage, *id))
                        })
                        .collect();
                    near.sort_by_key(|(distance, born, ..)| (*distance, *born));
                    let mut enough = FIXED_ZERO;
                    let (mut hunters, mut others) = (Vec::new(), Vec::new());
                    for (.., damage, id) in near {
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
        (Entity, &Position, &Health, Option<&AttackTarget>, Has<MoveTarget>, Has<Behind>, Option<&Marcher>),
        With<GroupPace>,
    >,
    marches: Res<Marches>,
    positions: Query<&Position, Without<Dead>>,
) {
    for (unit, pos, health, target, moving, behind, marcher) in marching.iter() {
        // In a front the thick ones are the first at the enemy too.
        let after = behind || health.max < THICK && marcher.is_some_and(|m| marches.charges(m));
        let charge = if after { LAST_STEP } else { CHARGE_RADIUS };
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
            .remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, MoveTarget, Path, DugIn)>()
            .remove::<OnAMarch>();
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

/// Who has a line in a scene gets up for it. The fight holds, and nobody talks
/// lying on the ground.
pub fn stand_up_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut fallen: Query<(Entity, &HeroIdentity, &Owner, &mut Health), (With<Downed>, Without<Dead>)>,
) {
    if campaign.on_stage.is_empty() {
        return;
    }
    let speakers = std::mem::take(&mut campaign.on_stage);
    for (unit, hero, owner, mut health) in fallen.iter_mut() {
        if owner.player_id == 0 && speakers.iter().any(|s| s == hero_name(hero.hero_id)) {
            health.current = health.max * Fixed::from_num(BACK_UP_HEALTH);
            commands.entity(unit).remove::<(Downed, StatModifiers)>();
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
pub(super) fn tiles_around(map: &GameMap, middle: GridPos, n: usize, walker: FactionId) -> Vec<GridPos> {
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
