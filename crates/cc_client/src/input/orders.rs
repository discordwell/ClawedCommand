//! The orders on offer for what is selected, each with its key. The panel
//! shows them as buttons and the keyboard listens for their keys, both from
//! this one list, so a key and its button cannot come to differ.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::abilities::{AbilityActivation, AbilityId, Aim, ability_def, aim_of};
use cc_core::building_stats::building_stats;
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilitySlots, AbilityState, Building, BuildingKind, Dead, Faction, Owner, Producer,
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
    /// The same for the nearest of them, once a click has said where.
    AimAbility(UnitKind, u8, AbilityId),
    /// The next of the tricks that found no key.
    MoreTricks,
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

/// Which trick is on which key. That stays as long as the same ones are
/// selected: who dies leaves a gap, and nobody else's key moves into it.
#[derive(Resource, Default)]
pub struct TrickKeys {
    picked: Vec<Entity>,
    known: Vec<Trick>,
    /// With more tricks than keys: how often the player has gone on to the next.
    page: usize,
}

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
    units: Query<Picked, (With<Selected>, Without<Dead>)>,
    everybody: Query<(Entity, &UnitType, &Owner), Without<Dead>>,
    buildings: Query<SelectedBuilding, (With<Selected>, Without<UnderConstruction>)>,
    campaign: Option<Res<CampaignState>>,
    mut keys: ResMut<TrickKeys>,
    mut card: ResMut<OrderCard>,
) {
    // A mission may say what can be built in it, and only that trains then.
    let mission = campaign
        .as_ref()
        .filter(|c| c.phase == CampaignPhase::InMission)
        .and_then(|c| c.current_mission.as_ref());
    let builds: &[BuildingKind] = mission.map_or(&[], |m| &m.builds);
    let offered = |kind: BuildingKind| builds.is_empty() || builds.contains(&kind);
    let purse = resources
        .as_ref()
        .and_then(|r| r.players.get(LOCAL_PLAYER as usize));
    let mut orders = Vec::new();
    let picked: Vec<_> = units.iter().filter(|(_, _, o, ..)| o.player_id == LOCAL_PLAYER).collect();
    let worker = everybody
        .iter()
        .find(|(_, u, o)| o.player_id == LOCAL_PLAYER && u.kind.is_worker())
        .map(|(_, u, _)| u.kind);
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
    } else if !picked.is_empty() {
        let mut attack = Order::new(KeyCode::KeyG, "Attack-move", Does::AttackMove);
        if *mode == InputMode::AttackMove {
            attack.ready = Ready::On;
            attack.note = "click a place".into();
        }
        orders.push(attack);
        orders.push(Order::new(KeyCode::KeyH, "Stop", Does::Stop));
        orders.push(Order::new(KeyCode::KeyH, "Hold", Does::Hold).with_shift());
        // Also when fighters are picked: a worker comes by itself.
        let works = picked.iter().any(|(_, u, ..)| u.kind.is_worker());
        let base = mission.is_none() || !builds.is_empty();
        if works || worker.is_some() && base {
            orders.push(Order::new(KeyCode::KeyB, "Build", Does::OpenBuildMenu));
        }
        let gpu = purse.map_or(0, |p| p.gpu_cores);
        keys.follow(&picked, |unit| everybody.contains(unit));
        orders.extend(keys.orders(gpu, *mode));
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

type Picked<'a> = (Entity, &'a UnitType, &'a Owner, Option<&'a AbilitySlots>, Option<&'a Who>);

/// An ability the selected units offer: whose it is, and how far the one is who
/// is ready for it, or will be first.
#[derive(Clone, Copy)]
struct Trick {
    id: AbilityId,
    kind: UnitKind,
    /// Kelpie, or a kind if several can do it.
    who: Who,
    slot: u8,
    about: &'static str,
    /// `None`: nobody is left who can do it.
    state: Option<AbilityState>,
}

/// What these can do. All of one kind show everything they have; in a mixed
/// crowd those that are aimed come first, for these one wants to find.
fn tricks_of(units: &[Picked]) -> Vec<Trick> {
    let mut tricks: Vec<Trick> = Vec::new();
    for (_, unit, _, slots, who) in units {
        let who = who.copied().unwrap_or(Who::Kind(unit.kind));
        for (i, state) in slots.iter().flat_map(|s| s.slots.iter().enumerate()) {
            let Some(about) = what_it_does(state.id) else { continue };
            let sooner = |s: &AbilityState| (!s.is_ready(), s.cooldown_remaining);
            match tricks.iter_mut().find(|t| t.id == state.id) {
                Some(known) => {
                    if known.state.is_none_or(|k| sooner(state) < sooner(&k)) {
                        known.state = Some(*state);
                    }
                    if known.who != who {
                        known.who = Who::Kind(known.kind);
                    }
                }
                None => tricks.push(Trick { id: state.id, kind: unit.kind, who, slot: i as u8, about, state: Some(*state) }),
            }
        }
    }
    let mixed = tricks.iter().any(|t| t.kind != tricks[0].kind);
    tricks.sort_by_key(|t| (mixed && aim_of(t.id) == Aim::Here, t.kind as usize, t.slot));
    tricks
}

impl TrickKeys {
    /// Look at who is selected now.
    fn follow(&mut self, picked: &[Picked], lives: impl Fn(Entity) -> bool) {
        let now: Vec<Entity> = picked.iter().map(|(unit, ..)| *unit).collect();
        let tricks = tricks_of(picked);
        let nobody_new = now.iter().all(|unit| self.picked.contains(unit));
        if nobody_new && self.picked.iter().all(|unit| now.contains(unit) || !lives(*unit)) {
            for known in &mut self.known {
                let now = tricks.iter().find(|t| t.id == known.id);
                known.state = now.and_then(|t| t.state);
                known.who = now.map_or(known.who, |t| t.who);
            }
            for trick in tricks {
                if !self.known.iter().any(|t| t.id == trick.id) {
                    self.known.push(trick);
                }
            }
        } else {
            *self = Self { picked: now, known: tricks, page: 0 };
        }
    }

    fn orders(&self, gpu: u32, mode: InputMode) -> Vec<Order> {
        let kinds = self.known.iter().any(|t| t.kind != self.known[0].kind);
        let pages = self.known.len().div_ceil(ABILITY_KEYS.len()).max(1);
        let page = self.page % pages;
        let here = self.known.iter().skip(page * ABILITY_KEYS.len());
        let mut orders: Vec<Order> =
            ABILITY_KEYS.into_iter().zip(here).map(|(key, trick)| trick.order(key, gpu, mode, kinds)).collect();
        if pages > 1 {
            let mut more = Order::new(KeyCode::Tab, "More", Does::MoreTricks);
            more.note = format!("{} of {pages}", page + 1);
            orders.push(more);
        }
        orders
    }
}

impl Trick {
    /// `named`: say who does it, for there are others.
    fn order(&self, key: KeyCode, gpu: u32, mode: InputMode, named: bool) -> Order {
        let Trick { id, kind, who, slot, about, state } = *self;
        let ability = ability_def(id);
        let aim = aim_of(id);
        let does = match aim {
            Aim::Here => Does::Ability(kind, slot),
            _ => Does::AimAbility(kind, slot, id),
        };
        let mut order = Order { about, ..Order::new(key, called(id), does) };
        let Some(state) = state else {
            order.ready = Ready::No;
            order.note = "nobody left".into();
            return order;
        };
        if matches!(mode, InputMode::Aim { ability, .. } if ability == id) {
            order.ready = Ready::On;
            order.note = if aim == Aim::Foe { "click an enemy" } else { "click a place" }.into();
        } else if ability.activation == AbilityActivation::Toggle && state.active {
            order.ready = Ready::On;
            order.note = "on".into();
        } else if ability.max_charges > 0 && state.charges == 0 || ability.max_charges == 0 && state.cooldown_remaining > 0 {
            order.ready = Ready::No;
            order.note = format!("{} s", state.cooldown_remaining.div_ceil(10));
        } else if ability.gpu_cost > gpu {
            order.ready = Ready::No;
            order.note = format!("{} GPU short", ability.gpu_cost - gpu);
        } else if ability.gpu_cost > 0 {
            order.note = format!("{} GPU", ability.gpu_cost);
        } else if named {
            order.note = who.name().into();
        }
        order
    }
}

/// What a trick is called, on its button and over who does it.
pub fn called(trick: AbilityId) -> String {
    spaced(&format!("{trick:?}").replace("Ability", ""))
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
    keys: ResMut<'w, TrickKeys>,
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
    /// Carry out an order, from its key or its button alike.
    pub fn carry_out(&mut self, order: &Order) {
        if order.ready == Ready::No {
            return;
        }
        // Whatever else is ordered, nobody aims any longer.
        if matches!(*self.mode, InputMode::Aim { .. }) && !matches!(order.does, Does::AimAbility(..)) {
            *self.mode = InputMode::Normal;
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
            Does::OpenBuildMenu => *self.mode = InputMode::BuildMenu,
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
            Does::AimAbility(kind, slot, ability) => {
                let aim = InputMode::Aim { kind, slot, ability };
                *self.mode = if *self.mode == aim { InputMode::Normal } else { aim };
            }
            Does::MoreTricks => self.keys.page += 1,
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
    use cc_core::abilities::unit_abilities;
    use cc_core::hero::HeroId;

    #[test]
    fn keys_are_written_as_on_the_keyboard() {
        let hold = Order::new(KeyCode::KeyH, "Hold", Does::Hold).with_shift();
        assert_eq!(hold.key_name(), "Shift+H");
        let back = Order::new(KeyCode::Escape, "Back", Does::CloseBuildMenu);
        assert_eq!(back.key_name(), "Esc");
        assert_eq!(spaced("ShieldWall"), "Shield wall");
    }

    fn select(app: &mut App, kind: UnitKind) -> Entity {
        let slots = AbilitySlots::from_abilities(unit_abilities(kind));
        app.world_mut().spawn((UnitType { kind }, Owner { player_id: LOCAL_PLAYER }, slots, Selected)).id()
    }

    fn keys(app: &mut App) -> Vec<(KeyCode, String, Ready)> {
        app.update();
        let card = &app.world().resource::<OrderCard>().0;
        let tricks = card.iter().filter(|o| matches!(o.does, Does::Ability(..) | Does::AimAbility(..)));
        tricks.map(|o| (o.key, o.label.clone(), o.ready)).collect()
    }

    #[test]
    fn a_trick_names_the_hero_who_does_it() {
        let mut app = App::new();
        app.init_resource::<InputMode>()
            .init_resource::<TrickKeys>()
            .init_resource::<OrderCard>()
            .add_systems(Update, update_order_card);
        let patches = select(&mut app, UnitKind::Mouser);
        select(&mut app, UnitKind::Chonk);
        // The picture, and with it who it is, comes a moment after the unit.
        keys(&mut app);
        app.world_mut().entity_mut(patches).insert(Who::Hero(HeroId::Patches));
        keys(&mut app);
        let card = &app.world().resource::<OrderCard>().0;
        let tag = card.iter().find(|o| o.label == "Tag").map(|o| o.note.as_str());
        assert_eq!(tag, Some("Patches"));
    }

    /// Regression: with every one of a mixed crowd that fell, the tricks of the
    /// others moved to other keys, in the middle of the fight.
    #[test]
    fn who_dies_moves_nobody_elses_key() {
        let mut app = App::new();
        app.init_resource::<InputMode>()
            .init_resource::<TrickKeys>()
            .init_resource::<OrderCard>()
            .add_systems(Update, update_order_card);
        let mouser = select(&mut app, UnitKind::Mouser);
        select(&mut app, UnitKind::Chonk);
        select(&mut app, UnitKind::Hisser);
        let before = keys(&mut app);
        assert_eq!(before.len(), 3, "{before:?}");
        app.world_mut().entity_mut(mouser).insert(Dead).remove::<Selected>();
        let after = keys(&mut app);
        for (key, label, ready) in before {
            let left = if label == "Tag" { Ready::No } else { ready };
            assert!(after.contains(&(key, label, left)), "{after:?}");
        }

        // More tricks than keys: the next ones come onto the same keys.
        select(&mut app, UnitKind::Yowler);
        let first = keys(&mut app);
        app.world_mut().resource_mut::<TrickKeys>().page += 1;
        let next = keys(&mut app);
        assert!(!next.is_empty() && next.iter().all(|(_, label, _)| first.iter().all(|(_, l, _)| l != label)));
    }
}
