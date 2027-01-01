//! The orders on offer for what is selected, each with its key. The panel
//! shows them as buttons and the keyboard listens for their keys, both from
//! this one list, so a key and its button cannot come to differ.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::abilities::{AbilityActivation, ability_def};
use cc_core::building_stats::building_stats;
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilitySlots, BuildOrder, Building, BuildingKind, Dead, Faction, MoveTarget, Owner, Producer,
    ProductionQueue, ResearchQueue, Researcher, Selected, UnderConstruction, UnitKind, UnitType,
    UpgradeType,
};
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;
use cc_sim::ai::fsm::faction_map;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{CommandQueue, PlayerResourceState, PlayerResources};
use cc_voice::words::act::faction_of;

use super::InputMode;
use crate::LOCAL_PLAYER;
use crate::tricks::{what_it_brings, what_it_does};
use crate::who::Who;

/// What a button or its key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Stop,
    Hold,
    AttackMove,
    OpenBuildMenu,
    CloseBuildMenu,
    Place(BuildingKind),
    /// This slot of every selected unit of that kind.
    Ability(UnitKind, u8),
    Train(Entity, UnitKind),
    CancelTraining(Entity),
    Research(Entity, UpgradeType),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Yes,
    /// Switched on: attack-move waiting for its click, a stance held.
    On,
    /// Cannot be done now; the note says why.
    No,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub key: KeyCode,
    pub shift: bool,
    pub label: String,
    /// Price, time left, or what is missing.
    pub note: String,
    /// What it does, for who rests on its button.
    pub about: &'static str,
    pub ready: Ready,
    pub does: Does,
}

impl Order {
    fn new(key: KeyCode, label: impl Into<String>, does: Does) -> Self {
        Self {
            key,
            shift: false,
            label: label.into(),
            note: String::new(),
            about: "",
            ready: Ready::Yes,
            does,
        }
    }

    fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }

    fn priced(mut self, price: Price, purse: Option<&PlayerResourceState>, side: Faction) -> Self {
        self.note = price.written(side);
        if let Some(missing) = purse.and_then(|p| price.missing(p, side)) {
            self.ready = Ready::No;
            self.note = missing;
        }
        self
    }

    /// The key as it is written on the button.
    pub fn key_name(&self) -> String {
        let name = match self.key {
            KeyCode::Escape => "Esc".to_string(),
            key => format!("{key:?}").trim_start_matches("Key").to_string(),
        };
        if self.shift { format!("Shift+{name}") } else { name }
    }
}

#[derive(Clone, Copy, Default)]
struct Price {
    food: u32,
    gpu: u32,
    supply: u32,
}

impl Price {
    fn missing(self, purse: &PlayerResourceState, side: Faction) -> Option<String> {
        if purse.food < self.food {
            Some(format!("{} {} short", self.food - purse.food, food_word(side)))
        } else if purse.gpu_cores < self.gpu {
            Some(format!("{} GPU short", self.gpu - purse.gpu_cores))
        } else if self.supply > 0 && purse.supply + self.supply > purse.supply_cap {
            Some(format!("no room, build a {}", faction_map(side).supply.display_name()))
        } else {
            None
        }
    }

    fn written(self, side: Faction) -> String {
        let food = format!("{} {}", self.food, food_word(side));
        if self.gpu > 0 { format!("{food} {} GPU", self.gpu) } else { food }
    }
}

/// What a side calls what its workers bring home. The raccoons eat none of it.
pub fn food_word(side: Faction) -> &'static str {
    if side == Faction::Llama { "scrap" } else { "food" }
}

/// The orders on offer this frame.
#[derive(Resource, Default, Debug, PartialEq)]
pub struct OrderCard(pub Vec<Order>);

/// What the workers of a side can build, the same key for the same purpose.
fn build_keys(worker: UnitKind) -> [(KeyCode, BuildingKind); 7] {
    let side = [
        Faction::CatGpt,
        Faction::TheClawed,
        Faction::SeekersOfTheDeep,
        Faction::TheMurder,
        Faction::Llama,
        Faction::Croak,
    ]
    .map(faction_map)
    .into_iter()
    .find(|side| side.worker == worker)
    .unwrap_or_else(|| faction_map(Faction::CatGpt));
    [
        (KeyCode::KeyT, side.barracks),
        (KeyCode::KeyF, side.resource_depot),
        (KeyCode::KeyL, side.supply),
        (KeyCode::KeyS, side.tech),
        (KeyCode::KeyP, side.research),
        (KeyCode::KeyC, side.garrison),
        (KeyCode::KeyR, side.defense_tower),
    ]
}
const TRAIN_KEYS: [KeyCode; 4] = [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE, KeyCode::KeyR];
/// W moves the camera while units are selected.
const ABILITY_KEYS: [KeyCode; 3] = [KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyR];
const RESEARCH: [(KeyCode, UpgradeType, &str); 5] = [
    (KeyCode::KeyZ, UpgradeType::SharperClaws, "Sharper claws"),
    (KeyCode::KeyC, UpgradeType::ThickerFur, "Thicker fur"),
    (KeyCode::KeyF, UpgradeType::NimblePaws, "Nimble paws"),
    (KeyCode::KeyT, UpgradeType::SiegeTraining, "Siege training"),
    (KeyCode::KeyY, UpgradeType::MechPrototype, "Mech prototype"),
];

/// "ShieldWall" as people write it.
pub fn spaced(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

type SelectedBuilding<'a> = (
    Entity,
    &'a Building,
    &'a Owner,
    Option<&'a Producer>,
    Option<&'a ProductionQueue>,
    Option<&'a Researcher>,
    Option<&'a ResearchQueue>,
);

pub fn update_order_card(
    mode: Res<InputMode>,
    resources: Option<Res<PlayerResources>>,
    units: Query<(&UnitType, &Owner, Option<&AbilitySlots>), With<Selected>>,
    everybody: Query<(&UnitType, &Owner), Without<Dead>>,
    buildings: Query<SelectedBuilding, (With<Selected>, Without<UnderConstruction>)>,
    campaign: Option<Res<CampaignState>>,
    mut card: ResMut<OrderCard>,
) {
    // A mission may say what can be built in it, and only that trains then.
    let builds: &[BuildingKind] = campaign
        .as_ref()
        .filter(|c| c.phase == CampaignPhase::InMission)
        .and_then(|c| c.current_mission.as_ref())
        .map_or(&[], |m| &m.builds);
    let offered = |kind: BuildingKind| builds.is_empty() || builds.contains(&kind);
    let purse = resources
        .as_ref()
        .and_then(|r| r.players.get(LOCAL_PLAYER as usize));
    let mut orders = Vec::new();
    let mut mine = units.iter().filter(|(_, o, _)| o.player_id == LOCAL_PLAYER);
    let worker = everybody
        .iter()
        .find(|(u, o)| o.player_id == LOCAL_PLAYER && u.kind.is_worker())
        .map(|(u, _)| u.kind);
    if let (InputMode::BuildMenu, Some(worker)) = (*mode, worker) {
        let side = faction_of(worker).unwrap_or(Faction::CatGpt);
        for (key, kind) in build_keys(worker).into_iter().filter(|(_, kind)| offered(*kind)) {
            let stats = building_stats(kind);
            let price = Price { food: stats.food_cost, gpu: stats.gpu_cost, supply: 0 };
            let mut order = Order::new(key, kind.display_name(), Does::Place(kind)).priced(price, purse, side);
            order.note = format!("{}. {}", what_for(kind), order.note);
            orders.push(order);
        }
        orders.push(Order::new(KeyCode::Escape, "Back", Does::CloseBuildMenu));
    } else if let Some((first, _, slots)) = mine.next() {
        let mut attack = Order::new(KeyCode::KeyG, "Attack-move", Does::AttackMove);
        if *mode == InputMode::AttackMove {
            attack.ready = Ready::On;
            attack.note = "click a place".into();
        }
        orders.push(attack);
        orders.push(Order::new(KeyCode::KeyH, "Stop", Does::Stop));
        orders.push(Order::new(KeyCode::KeyH, "Hold", Does::Hold).with_shift());
        // Also when fighters are picked: the key finds a worker by itself.
        let works = first.kind.is_worker() || mine.any(|(u, _, _)| u.kind.is_worker());
        if works || worker.is_some() && !builds.is_empty() {
            orders.push(Order::new(KeyCode::KeyB, "Build", Does::OpenBuildMenu));
        }
        for (i, slot) in slots.iter().flat_map(|s| s.slots.iter().enumerate()) {
            let ability = ability_def(slot.id);
            let Some(about) = what_it_does(slot.id) else {
                continue;
            };
            let label = spaced(&format!("{:?}", slot.id));
            let does = Does::Ability(first.kind, i as u8);
            let mut order = Order { about, ..Order::new(ABILITY_KEYS[i], label, does) };
            let gpu = purse.map_or(0, |p| p.gpu_cores);
            if ability.activation == AbilityActivation::Toggle && slot.active {
                order.ready = Ready::On;
                order.note = "on".into();
            } else if slot.cooldown_remaining > 0 {
                order.ready = Ready::No;
                order.note = format!("{} s", slot.cooldown_remaining.div_ceil(10));
            } else if ability.gpu_cost > gpu {
                order.ready = Ready::No;
                order.note = format!("{} GPU short", ability.gpu_cost - gpu);
            } else if ability.gpu_cost > 0 {
                order.note = format!("{} GPU", ability.gpu_cost);
            }
            orders.push(order);
        }
    } else if let Some(building) = buildings
        .iter()
        .find(|(_, _, owner, ..)| owner.player_id == LOCAL_PLAYER)
        .filter(|(_, b, ..)| offered(b.kind) || building_stats(b.kind).build_time == 0)
    {
        building_orders(building, purse, &mut orders);
        if worker.is_some() {
            orders.push(Order::new(KeyCode::KeyB, "Build", Does::OpenBuildMenu));
        }
    } else if worker.is_some() {
        // Nobody picked: the key finds a worker by itself.
        orders.push(Order::new(KeyCode::KeyB, "Build", Does::OpenBuildMenu));
    }
    card.set_if_neq(OrderCard(orders));
}

fn building_orders(
    (entity, building, _, producer, queue, researcher, research): SelectedBuilding,
    purse: Option<&PlayerResourceState>,
    orders: &mut Vec<Order>,
) {
    let side = building_stats(building.kind)
        .can_produce
        .iter()
        .find_map(|kind| faction_of(*kind))
        .unwrap_or(Faction::CatGpt);
    let known = |upgrade| purse.is_some_and(|p| p.completed_upgrades.contains(&upgrade));
    if producer.is_some() {
        for (key, kind) in TRAIN_KEYS.into_iter().zip(building_stats(building.kind).can_produce) {
            let stats = base_stats(*kind);
            let price = Price {
                food: stats.food_cost,
                gpu: stats.gpu_cost,
                supply: stats.supply_cost,
            };
            let label = Who::Kind(*kind).name();
            let mut order = Order::new(key, label, Does::Train(entity, *kind)).priced(price, purse, side);
            order.about = Who::Kind(*kind).good_at();
            let needs = match kind {
                UnitKind::Catnapper => Some((UpgradeType::SiegeTraining, "needs siege training")),
                UnitKind::MechCommander => {
                    Some((UpgradeType::MechPrototype, "needs mech prototype"))
                }
                _ => None,
            };
            if let Some((_, why)) = needs.filter(|(upgrade, _)| !known(*upgrade)) {
                order.ready = Ready::No;
                order.note = why.into();
            }
            orders.push(order);
        }
        if queue.is_some_and(|q| !q.queue.is_empty()) {
            orders.push(Order::new(KeyCode::KeyX, "Cancel", Does::CancelTraining(entity)));
        }
    }
    if researcher.is_some() {
        let busy = research.is_some_and(|r| !r.queue.is_empty());
        let of_cats = || RESEARCH.map(|(key, upgrade, label)| (key, upgrade, label.to_string())).to_vec();
        let of_others = || {
            let keys = [KeyCode::KeyZ, KeyCode::KeyC, KeyCode::KeyF];
            let upgrades = faction_map(side).research_upgrades;
            keys.into_iter().zip(upgrades).map(|(k, u)| (k, u, spaced(&format!("{u:?}")))).collect()
        };
        for (key, upgrade, label) in if side == Faction::CatGpt { of_cats() } else { of_others() } {
            if known(upgrade) {
                continue;
            }
            let stats = upgrade_stats(upgrade);
            let price = Price { food: stats.food_cost, gpu: stats.gpu_cost, supply: 0 };
            let mut order =
                Order::new(key, label, Does::Research(entity, upgrade)).priced(price, purse, side);
            order.about = what_it_brings(upgrade);
            if busy {
                order.note = "queued after this one".into();
            }
            orders.push(order);
        }
    }
}

/// Everything an order touches when it is carried out.
#[derive(SystemParam)]
pub struct Desk<'w, 's> {
    pub queue: ResMut<'w, CommandQueue>,
    pub mode: ResMut<'w, InputMode>,
    units: Query<
        'w,
        's,
        (Entity, &'static UnitType, &'static Owner, Option<&'static AbilitySlots>),
        With<Selected>,
    >,
    workers: Query<
        'w,
        's,
        (Entity, &'static UnitType, &'static Owner, Has<MoveTarget>, Has<BuildOrder>),
        Without<Dead>,
    >,
}

/// A word on what a building is good for, beside its price.
fn what_for(kind: BuildingKind) -> &'static str {
    use crate::renderer::building_gen::{BuildingRole, building_role};
    match building_role(kind) {
        BuildingRole::Hq => "Home",
        BuildingRole::Barracks => "Fighters",
        BuildingRole::ResourceDepot => "Shorter ways",
        BuildingRole::SupplyDepot => "Ten beds",
        BuildingRole::TechBuilding => "Big ones",
        BuildingRole::Research => "Upgrades",
        BuildingRole::Garrison => "A gate",
        BuildingRole::DefenseTower => "Shoots",
    }
}

impl Desk<'_, '_> {
    /// Pick a worker when none is picked: one that stands, if there is one,
    /// and none that already goes to build. Who was picked for the last house
    /// is still picked and on the way to it: then another one is fetched.
    fn fetch_a_worker(&mut self) {
        let mine = |owner: &Owner| owner.player_id == LOCAL_PLAYER;
        let builds = |worker: Entity| self.workers.get(worker).is_ok_and(|(.., builds)| builds);
        if self.units.iter().any(|(e, u, o, _)| mine(o) && u.kind.is_worker() && !builds(e)) {
            return;
        }
        let free = self
            .workers
            .iter()
            .filter(|(_, u, o, ..)| mine(o) && u.kind.is_worker())
            .min_by_key(|(.., walks, builds)| (*builds, *walks));
        if let Some((worker, ..)) = free {
            self.queue.push(GameCommand::Deselect);
            self.queue.push(GameCommand::Select { unit_ids: vec![EntityId::from_entity(worker)] });
        }
    }

    /// Carry out an order, from its key or its button alike.
    pub fn carry_out(&mut self, order: &Order) {
        if order.ready == Ready::No {
            return;
        }
        let mine = self.units.iter().filter(|(_, _, o, _)| o.player_id == LOCAL_PLAYER);
        let unit_ids: Vec<EntityId> = mine.map(|(e, ..)| EntityId(e.to_bits())).collect();
        let id = |e: Entity| EntityId(e.to_bits());
        match order.does {
            Does::Stop => self.queue.push(GameCommand::Stop { unit_ids }),
            Does::Hold => self.queue.push(GameCommand::HoldPosition { unit_ids }),
            Does::AttackMove => {
                *self.mode = match *self.mode {
                    InputMode::AttackMove => InputMode::Normal,
                    _ => InputMode::AttackMove,
                }
            }
            Does::OpenBuildMenu => {
                self.fetch_a_worker();
                *self.mode = InputMode::BuildMenu;
            }
            Does::CloseBuildMenu => *self.mode = InputMode::Normal,
            Does::Place(kind) => *self.mode = InputMode::BuildPlacement { kind },
            Does::Ability(kind, slot) => {
                for (unit, unit_type, owner, slots) in self.units.iter() {
                    let has_it = unit_type.kind == kind && slots.is_some();
                    if has_it && owner.player_id == LOCAL_PLAYER {
                        self.queue.push(GameCommand::ActivateAbility {
                            unit_id: id(unit),
                            slot,
                            target: AbilityTarget::SelfCast,
                        });
                    }
                }
            }
            Does::Train(building, unit_kind) => self.queue.push(GameCommand::TrainUnit {
                building: id(building),
                unit_kind,
            }),
            Does::CancelTraining(building) => self.queue.push(GameCommand::CancelQueue {
                building: id(building),
            }),
            Does::Research(building, upgrade) => self.queue.push(GameCommand::Research {
                building: id(building),
                upgrade,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_as_on_the_keyboard() {
        let hold = Order::new(KeyCode::KeyH, "Hold", Does::Hold).with_shift();
        assert_eq!(hold.key_name(), "Shift+H");
        let back = Order::new(KeyCode::Escape, "Back", Does::CloseBuildMenu);
        assert_eq!(back.key_name(), "Esc");
        assert_eq!(spaced("ShieldWall"), "Shield wall");
    }
}
