//! What a mission with a base of its own needs besides the skirmish's rules:
//! things to fetch, scrap from who falls, workers who go back to work, and a
//! base that is remembered for a later mission.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    HeroIdentity,
    AttackMoveTarget, AttackTarget, BuildOrder, Building, BuildingKind, Dead, Downed, Gathering,
    GridCell, Health, HoldPosition, MoveTarget, Owner, Position, ProductionQueue, ResourceDeposit, ResourceType,
    UnderConstruction, UnitKind, UnitType, Velocity,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::{FIXED_ZERO, Fixed};
use cc_core::mission::{BuildingSpawn, MissionDefinition, base_flag};
use cc_core::unit_stats::base_stats;

use crate::resources::{CommandQueue, PlayerResources};

use super::junk::Load;
use super::state::{CampaignState, PersistentCampaignState};

/// Ticks a worker stands about before it goes back to work, and how near an
/// enemy must not be (tiles).
const BREAK_TICKS: u32 = 15;
const TOO_NEAR: i32 = 7;

/// A Grease Monkey mends houses this near (tiles), by so much a tick.
const MENDS_WITHIN: i32 = 4;
const MENDS: f32 = 0.8;

/// The picture of a deposit (`DepositSpawn::picture`).
#[derive(Component, Debug, Clone)]
pub struct DepositPicture(pub String);

/// Has worked here before, and knows what to do when there is nothing to do.
#[derive(Component, Default)]
pub struct KnowsTheWork {
    idle: u32,
}

/// Somebody fell and was worth something.
#[derive(Message, Debug, Clone, Copy)]
pub struct Salvaged {
    pub at: WorldPos,
    pub amount: u32,
}

/// A yard was lost, or won back.
#[derive(Message, Debug, Clone)]
pub struct YardTurned {
    pub name: String,
    pub at: GridPos,
    pub lost: bool,
}

/// The counter of yards that are held.
pub const HELD: &str = "yards.held";

/// What the player has, and what is on its way.
#[derive(SystemParam)]
pub struct Base<'w, 's> {
    buildings: Query<
        'w,
        's,
        (&'static Building, &'static Position, &'static Owner, Has<UnderConstruction>),
        Without<Dead>,
    >,
    plans: Query<'w, 's, (&'static BuildOrder, &'static Owner), Without<Dead>>,
    queues: Query<'w, 's, (&'static ProductionQueue, &'static Owner), Without<Dead>>,
    crew: Query<'w, 's, (&'static UnitType, &'static Owner, Has<Gathering>), Without<Dead>>,
}

impl Base<'_, '_> {
    pub fn built(&self, kind: BuildingKind, near: Option<GridPos>, radius: i32, begun: bool) -> u32 {
        let there = |at: GridPos| {
            near.is_none_or(|n| (n.x - at.x).abs() <= radius && (n.y - at.y).abs() <= radius)
        };
        let stand = self.buildings.iter().filter(|(b, at, owner, rises)| {
            b.kind == kind
                && owner.player_id == 0
                && (begun || !rises)
                && there(at.world.to_grid())
        });
        let plans = self.plans.iter().filter(|(plan, owner)| {
            begun && plan.building_kind == kind && owner.player_id == 0 && there(plan.position)
        });
        (stand.count() + plans.count()) as u32
    }

    /// Where the player's own house of this kind stands.
    pub fn house(&self, kind: BuildingKind) -> Option<WorldPos> {
        let mine = self.buildings.iter().filter(|(b, _, o, _)| b.kind == kind && o.player_id == 0);
        mine.min_by_key(|(.., rises)| *rises).map(|(_, at, ..)| at.world)
    }

    pub fn has(&self, kinds: &[UnitKind]) -> u32 {
        let here = self.crew.iter().filter(|(u, o, _)| o.player_id == 0 && kinds.contains(&u.kind));
        let trained = self
            .queues
            .iter()
            .filter(|(_, o)| o.player_id == 0)
            .flat_map(|(q, _)| &q.queue)
            .filter(|(kind, _)| kinds.contains(kind));
        (here.count() + trained.count()) as u32
    }

    pub fn working(&self) -> u32 {
        self.crew.iter().filter(|(_, o, works)| *works && o.player_id == 0).count() as u32
    }
}

/// Lay out what there is to fetch.
pub(super) fn spawn_deposits(commands: &mut Commands, mission: &MissionDefinition) {
    for deposit in &mission.deposits {
        let mut entity = commands.spawn((
            Position { world: WorldPos::from_grid(deposit.at) },
            Velocity::zero(),
            GridCell { pos: deposit.at },
            ResourceDeposit { resource_type: deposit.kind, remaining: deposit.amount },
        ));
        if !deposit.picture.is_empty() {
            entity.insert(DepositPicture(deposit.picture.clone()));
        }
    }
}

/// Every house that stands when a mission begins: what its file lists, and the
/// base the player brings from an earlier one.
pub(super) fn houses(
    mission: &MissionDefinition,
    persistent: &PersistentCampaignState,
) -> Vec<BuildingSpawn> {
    let brought = mission.base.as_ref().map(|name| remembered(persistent, name)).unwrap_or_default();
    let listed = mission.player_setup.buildings.iter().filter(|b| !b.spare || brought.is_empty());
    let mut all: Vec<BuildingSpawn> = listed.cloned().collect();
    for house in &brought {
        if !all.iter().any(|b| b.position == house.position) {
            all.push(house.clone());
        }
    }
    all
}

fn remembered(persistent: &PersistentCampaignState, name: &str) -> Vec<BuildingSpawn> {
    let prefix = format!("base:{name}:");
    let mut houses: Vec<BuildingSpawn> = persistent
        .flags
        .iter()
        .filter_map(|flag| {
            let mut parts = flag.strip_prefix(&prefix)?.split(':');
            Some(BuildingSpawn {
                kind: parts.next()?.parse().ok()?,
                position: GridPos::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?),
                player_id: 0,
                pre_built: true,
                health: None,
                armed: true,
                bars: false,
                spare: false,
                lever: None,
                door: None,
            })
        })
        .collect();
    // A set has no order, and the order decides who shoots first.
    houses.sort_by_key(|h| (h.position.y, h.position.x));
    houses
}

/// `RememberBase` of this tick.
pub fn remember_base_system(
    mut campaign: ResMut<CampaignState>,
    buildings: Query<(&Building, &Position, &Owner), (Without<Dead>, Without<UnderConstruction>)>,
) {
    let Some(name) = campaign.base_to_remember.take() else {
        return;
    };
    let prefix = format!("base:{name}:");
    let old: Vec<String> =
        campaign.persistent.flags.iter().filter(|f| f.starts_with(&prefix)).cloned().collect();
    for flag in old {
        campaign.persistent.clear_flag(&flag);
    }
    for (building, pos, _) in buildings.iter().filter(|(_, _, o)| o.player_id == 0) {
        campaign.persistent.set_flag(base_flag(&name, building.kind, pos.world.to_grid()));
    }
}

/// A yard is held while a finished house of the player's stands there.
pub fn yard_system(
    mut campaign: ResMut<CampaignState>,
    mut turned: MessageWriter<YardTurned>,
    houses: Query<(&Position, &Owner), (With<Building>, Without<Dead>, Without<UnderConstruction>)>,
) {
    let Some(mission) = campaign.current_mission.clone().filter(|m| !m.yards.is_empty()) else {
        return;
    };
    // The houses of the setup come a moment after the mission.
    let first = !campaign.counters.contains_key(HELD);
    if first && houses.is_empty() {
        return;
    }
    let mut held = 0;
    for yard in &mission.yards {
        let stands = houses.iter().any(|(pos, owner)| {
            let at = pos.world.to_grid();
            owner.player_id == 0
                && (at.x - yard.at.x).abs() <= yard.radius
                && (at.y - yard.at.y).abs() <= yard.radius
        });
        held += i64::from(stands);
        let flag = format!("lost.{}", yard.id);
        if campaign.flags.contains(&flag) != stands {
            continue;
        }
        if stands {
            campaign.flags.remove(&flag);
        } else {
            campaign.flags.insert(flag);
        }
        if !first {
            turned.write(YardTurned { name: yard.name.clone(), at: yard.at, lost: !stands });
        }
    }
    if campaign.counters.get(HELD) != Some(&held) {
        campaign.counters.insert(HELD.into(), held);
    }
}

/// What a builder who fell was to build is not built: its price comes back.
pub fn refund_the_fallen_system(
    campaign: Res<CampaignState>,
    mut purses: ResMut<PlayerResources>,
    fallen: Query<(&BuildOrder, &Owner), Added<Dead>>,
) {
    if campaign.current_mission.is_none() {
        return;
    }
    for (plan, owner) in fallen.iter() {
        if let Some(purse) = purses.players.get_mut(owner.player_id as usize) {
            let price = building_stats(plan.building_kind);
            purse.food += price.food_cost;
            purse.gpu_cores += price.gpu_cost;
        }
    }
}

/// Who carries something for the story walks as the story says.
pub fn carriers_take_no_orders_system(
    mut queue: ResMut<CommandQueue>,
    carriers: Query<(), With<Load>>,
) {
    if carriers.is_empty() {
        return;
    }
    queue.commands.retain_mut(|order| {
        let (GameCommand::Move { unit_ids, .. }
        | GameCommand::AttackMove { unit_ids, .. }
        | GameCommand::Attack { unit_ids, .. }
        | GameCommand::HoldPosition { unit_ids }
        | GameCommand::Stop { unit_ids }) = &mut order.command
        else {
            return true;
        };
        if order.player_id.unwrap_or(0) == 0 {
            unit_ids.retain(|id| !carriers.contains(Entity::from_bits(id.0)));
        }
        !unit_ids.is_empty()
    });
}

/// Who falls of the enemies is scrap. Runs while the fallen are still there.
pub fn salvage_system(
    campaign: Res<CampaignState>,
    mut purses: ResMut<PlayerResources>,
    mut salvaged: MessageWriter<Salvaged>,
    fallen: Query<(&UnitType, &Owner, &Position), Added<Dead>>,
) {
    let share = campaign.current_mission.as_ref().map_or(0, |m| m.salvage);
    if share == 0 {
        return;
    }
    let Some(purse) = purses.players.first_mut() else {
        return;
    };
    for (unit, _, pos) in fallen.iter().filter(|(_, o, _)| o.player_id != 0) {
        let amount = base_stats(unit.kind).food_cost * share / 100;
        purse.food += amount;
        salvaged.write(Salvaged { at: pos.world, amount });
    }
}

/// Workers who have worked go back to it when nobody tells them anything else,
/// and a heap that is used up is gone.
#[allow(clippy::type_complexity)]
pub fn back_to_work_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    mut queue: ResMut<CommandQueue>,
    beginners: Query<
        Entity,
        (Or<(With<Gathering>, With<BuildOrder>)>, With<UnitType>, Without<KnowsTheWork>),
    >,
    mut idle: Query<
        (Entity, &Owner, &Position, &mut KnowsTheWork),
        (
            Without<Dead>,
            Without<Gathering>,
            Without<BuildOrder>,
            Without<MoveTarget>,
            Without<AttackTarget>,
            Without<AttackMoveTarget>,
            Without<HoldPosition>,
        ),
    >,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    others: Query<(&Position, &Owner), (With<UnitType>, Without<Dead>)>,
) {
    if campaign.current_mission.as_ref().is_none_or(|m| m.deposits.is_empty()) {
        return;
    }
    for worker in beginners.iter() {
        commands.entity(worker).insert(KnowsTheWork::default());
    }
    for (deposit, ..) in deposits.iter().filter(|(_, _, d)| d.remaining == 0) {
        commands.entity(deposit).despawn();
    }
    let reach = super::instincts::square(TOO_NEAR);
    for (worker, owner, pos, mut knows) in idle.iter_mut() {
        let danger = others.iter().any(|(at, o)| {
            o.player_id != owner.player_id && pos.world.distance_squared(at.world) <= reach
        });
        knows.idle = if danger { 0 } else { knows.idle + 1 };
        if knows.idle < BREAK_TICKS {
            continue;
        }
        knows.idle = 0;
        let nearest = deposits
            .iter()
            .filter(|(_, _, d)| d.remaining > 0 && d.resource_type == ResourceType::Food)
            .min_by_key(|(_, at, _)| pos.world.distance_squared(at.world));
        if let Some((deposit, ..)) = nearest {
            queue.push_for_player(
                owner.player_id,
                GameCommand::GatherResource {
                    unit_ids: vec![EntityId::from_entity(worker)],
                    deposit: EntityId::from_entity(deposit),
                },
            );
        }
    }
}

/// Houses and heroes of the player's stand as long as the mission says.
#[allow(clippy::type_complexity)]
pub fn sturdy_system(
    campaign: Res<CampaignState>,
    mut new: Query<
        (&Owner, &mut Health, Has<HeroIdentity>),
        Or<(Added<Building>, (Added<HeroIdentity>, With<UnitType>))>,
    >,
) {
    let Some(mission) = campaign.current_mission.as_ref() else { return };
    for (owner, mut health, hero) in &mut new {
        let percent = if hero { mission.heroes_stand } else { mission.sturdy };
        if percent == 0 || owner.player_id != 0 {
            continue;
        }
        let more = Fixed::from_num(percent) / Fixed::from_num(100);
        health.max *= more;
        health.current *= more;
    }
}

/// Grease Monkeys keep everything running.
pub fn mend_system(
    menders: Query<(&Position, &Owner, &UnitType), (Without<Dead>, Without<Downed>)>,
    mut houses: Query<
        (&Position, &Owner, &mut Health),
        (With<Building>, Without<Dead>, Without<UnderConstruction>),
    >,
) {
    let reach = super::instincts::square(MENDS_WITHIN);
    for (at, owner, mut health) in houses.iter_mut().filter(|(.., h)| h.current < h.max) {
        let hands = menders.iter().filter(|(pos, o, unit)| {
            unit.kind == UnitKind::GreaseMonkey
                && o.player_id == owner.player_id
                && pos.world.distance_squared(at.world) <= reach
        });
        let hands = Fixed::from_num(hands.count());
        if hands > FIXED_ZERO {
            health.current = (health.current + hands * Fixed::from_num(MENDS)).min(health.max);
        }
    }
}

/// What the houses of the setup add to the room for more units.
pub(super) fn room(houses: &[BuildingSpawn], player: u8) -> u32 {
    houses
        .iter()
        .filter(|h| h.player_id == player)
        .map(|h| building_stats(h.kind).supply_provided)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is built in one mission stands in the next, and what the next one
    /// lists as spare stands only for who brings nothing.
    #[test]
    fn a_base_is_found_again() {
        let mut persistent = PersistentCampaignState::default();
        let house = |x: i32, spare: bool| BuildingSpawn {
            kind: BuildingKind::TetanusTower,
            position: GridPos::new(x, 4),
            player_id: 0,
            pre_built: true,
            health: None,
            armed: true,
            bars: false,
            spare,
            lever: None,
            door: None,
        };
        let mut mission = MissionDefinition { base: Some("yards".into()), ..Default::default() };
        mission.player_setup.buildings = vec![house(3, false), house(9, true)];
        let places = |houses: Vec<BuildingSpawn>| -> Vec<i32> {
            houses.iter().map(|h| h.position.x).collect()
        };
        assert_eq!(places(houses(&mission, &persistent)), [3, 9]);
        for x in [3, 7] {
            persistent.set_flag(base_flag("yards", BuildingKind::TetanusTower, GridPos::new(x, 4)));
        }
        assert_eq!(places(houses(&mission, &persistent)), [3, 7]);
    }
}
