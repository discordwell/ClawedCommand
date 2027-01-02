//! What in the game makes which sound. These systems only look: they compare
//! what the simulation and the interface show with what they showed a moment
//! ago, and write [`PlaySound`].

use std::sync::Arc;

use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::abilities::{Aim, Strike, aim_of, strikes};
use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::{
    AttackStats, AttackType, AttackTypeMarker, Building, Dead, Gathering, Health, HeroIdentity, Look,
    Owner, Position, ProductionQueue, Projectile, ProjectileKind, Selected, UnderConstruction,
    UnitKind, UnitType,
};
use cc_core::coords::{WorldPos, world_to_screen};
use cc_core::math::Fixed;
use cc_core::mission::VoiceStyle;
use cc_core::status_effects::StatusEffectId;
use cc_sim::campaign::air::Air;
use cc_sim::campaign::state::{
    CampaignPhase, CampaignState, MissionResult, TimeLimitWarningEvent,
};
use cc_sim::resources::{CommandQueue, GameState, PlayerResources, SimClock};
use cc_sim::strait_sim::StraitCommands;
use cc_sim::systems::projectile_system::ProjectileHit;
use cc_sim::tricks::{Shown, TrickDone, TrickShown};

use super::{Animal, Hear, PlaySound, Sound, Talker, View, Vowel, music::FightHeat, view_of};
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::input::InputMode;
use crate::renderer::fog::FogOfWar;
use crate::ui::debrief::skips_debrief;
use crate::ui::dialogue::DialogueState;
use crate::ui::pause_menu::PauseMenuOpen;
use crate::ui::under_attack::{A_LOT, NEAR_A_HIT};

pub(super) fn register(app: &mut App) {
    app.init_resource::<OrdersHeard>()
        .add_systems(
            FixedUpdate,
            forget_sent_orders
                .after(cc_sim::systems::command_system::process_commands)
                .run_if(cc_sim::systems::game_is_playing),
        )
        .add_systems(
            PostUpdate,
            (
                buttons,
                console_and_pause,
                selection,
                orders,
                strait_orders,
                (blows, deaths, tricks, plain_tricks).run_if(cc_sim::systems::game_is_playing),
                base,
                news,
                dialogue,
                bubbles,
            )
                .in_set(Hear::Cues),
        );
    #[cfg(feature = "native")]
    app.add_systems(PostUpdate, spoken_orders.in_set(Hear::Cues));
}

type Sounds<'w> = MessageWriter<'w, PlaySound>;

/// Where a thing of the simulation is drawn.
fn drawn_at(pos: WorldPos) -> Vec2 {
    let s = world_to_screen(pos);
    Vec2::new(s.x, -s.y)
}

// ------------------------------------------------------------------ interface

fn buttons(
    mut sounds: Sounds,
    changed: Query<(Entity, &Interaction), (Changed<Interaction>, With<Button>)>,
    mut held: Local<Option<Entity>>,
) {
    for (entity, interaction) in &changed {
        match interaction {
            Interaction::Pressed => {
                *held = Some(entity);
                sounds.write(PlaySound::new(Sound::Click));
            }
            // Letting go of a button leaves the pointer over it; that is no news.
            Interaction::Hovered if held.take() != Some(entity) => {
                sounds.write(PlaySound::new(Sound::Hover));
            }
            _ => {}
        }
    }
}

fn console_and_pause(
    mut sounds: Sounds,
    mode: Res<InputMode>,
    paused: Res<PauseMenuOpen>,
    mut was: Local<(bool, bool)>,
) {
    let now = (*mode == InputMode::Prompt, paused.0);
    if now.0 && !was.0 {
        sounds.write(PlaySound::new(Sound::ConsoleOpen));
    }
    if now.1 != was.1 {
        sounds.write(PlaySound::new(Sound::Pause).rate(if now.1 { 1.0 } else { 1.12 }));
    }
    *was = now;
}

#[cfg(feature = "native")]
fn spoken_orders(mut sounds: Sounds, mut outcomes: MessageReader<cc_voice::events::VoiceOutcome>) {
    for outcome in outcomes.read() {
        let sound = if outcome.result.is_ok() { Sound::Understood } else { Sound::NotUnderstood };
        sounds.write(PlaySound::new(sound));
    }
}

// ------------------------------------------------------------------ units answer

type Unit = (&'static UnitType, Option<&'static HeroIdentity>, Option<&'static Look>);

/// Who it is to the eye, whatever the simulation makes it fight like.
fn animal((unit, hero, look): (&UnitType, Option<&HeroIdentity>, Option<&Look>)) -> Animal {
    match look {
        Some(Look::FeralMonkey | Look::FeralBruiser | Look::PackLeader) => Animal::Monkey,
        Some(Look::As(kind)) => Animal::of(*kind, None),
        Some(Look::Hero(hero)) => Animal::of(unit.kind, Some(*hero)),
        None => Animal::of(unit.kind, hero.map(|h| h.hero_id)),
    }
}

fn selection(
    mut sounds: Sounds,
    units: Query<(Unit, &Owner), Added<Selected>>,
    buildings: Query<&Owner, (Added<Selected>, With<Building>)>,
) {
    let mine = || units.iter().filter(|(_, owner)| owner.player_id == LOCAL_PLAYER);
    // One answers for all of them, a hero before anybody else.
    let speaker = mine().find(|(unit, _)| unit.1.is_some()).or_else(|| mine().next());
    if let Some((unit, _)) = speaker {
        sounds.write(PlaySound::new(Sound::Select(animal(unit))));
    } else if !buildings.is_empty() || !units.is_empty() {
        sounds.write(PlaySound::new(Sound::Click));
    }
}

/// How many orders in the queue have been answered. Orders wait there for the
/// next tick of the simulation, which is several frames away.
#[derive(Resource, Default)]
struct OrdersHeard(usize);

fn forget_sent_orders(mut heard: ResMut<OrdersHeard>) {
    heard.0 = 0;
}

fn orders(
    mut sounds: Sounds,
    queue: Res<CommandQueue>,
    mut heard: ResMut<OrdersHeard>,
    units: Query<Unit>,
) {
    let fresh = queue.commands.get(heard.0..).unwrap_or_default();
    for order in fresh {
        let mine = order.player_id.is_none_or(|p| p == LOCAL_PLAYER)
            && matches!(order.source, CommandSource::PlayerInput | CommandSource::VoiceCommand);
        if !mine {
            continue;
        }
        let answers = |ids: &[EntityId]| {
            let found = |id: &EntityId| units.get(Entity::try_from_bits(id.0)?).ok();
            let unit = ids.iter().filter_map(found).max_by_key(|(_, hero, _)| hero.is_some())?;
            Some(Sound::Accept(animal(unit)))
        };
        let sound = match &order.command {
            GameCommand::Move { unit_ids, .. }
            | GameCommand::Stop { unit_ids }
            | GameCommand::Attack { unit_ids, .. }
            | GameCommand::AttackMove { unit_ids, .. }
            | GameCommand::HoldPosition { unit_ids }
            | GameCommand::GatherResource { unit_ids, .. } => answers(unit_ids),
            GameCommand::ActivateAbility { unit_id, .. } => answers(&[*unit_id]),
            GameCommand::Build { builder, .. } => answers(&[*builder]),
            GameCommand::SetRallyPoint { .. } => Some(Sound::Mark),
            GameCommand::TrainUnit { .. }
            | GameCommand::Research { .. }
            | GameCommand::CancelQueue { .. }
            | GameCommand::CancelResearch { .. }
            | GameCommand::SetControlGroup { .. } => Some(Sound::Click),
            GameCommand::Select { .. }
            | GameCommand::Deselect
            | GameCommand::RecallControlGroup { .. } => None,
        };
        if let Some(sound) = sound {
            sounds.write(PlaySound::new(sound));
        }
    }
    heard.0 = queue.commands.len();
}

/// Drones do not meow.
fn strait_orders(mut sounds: Sounds, orders: Option<Res<StraitCommands>>, mut waiting: Local<usize>) {
    let now = orders.map_or(0, |o| o.0.len());
    if now > *waiting {
        sounds.write(PlaySound::new(Sound::Mark));
    }
    *waiting = now;
}

// ------------------------------------------------------------------ the fight

/// What the player can hear of the map: the view, and what the fog hides.
#[derive(SystemParam)]
struct Ears<'w, 's> {
    window: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    camera: Query<'w, 's, (&'static Transform, &'static Projection), With<Camera2d>>,
    fog: Option<Res<'w, FogOfWar>>,
}

impl Ears<'_, '_> {
    fn view(&self) -> Option<View> {
        view_of(&self.window, &self.camera)
    }

    fn fogged(&self, pos: WorldPos) -> bool {
        self.fog.as_ref().is_some_and(|fog| !fog.in_sight(pos.to_grid()))
    }
}

fn swing(kind: UnitKind, animal: Animal) -> (Sound, f32) {
    match animal {
        Animal::Chonk | Animal::Badger => (Sound::Thump, 1.0),
        // The otter fights with a stick.
        Animal::Otter => (Sound::Thump, 1.5),
        Animal::Monkey => (Sound::Thump, 1.35),
        Animal::Frog => (Sound::Splat, 1.1),
        Animal::Mouse => (Sound::Claw, 1.35),
        Animal::Raccoon if kind == UnitKind::HeapTitan => (Sound::Thump, 0.85),
        _ => (Sound::Claw, 1.0),
    }
}

/// Blows given and taken, from cooldowns that jump up and health that drops.
fn blows(
    mut sounds: Sounds,
    ears: Ears,
    time: Res<Time<Real>>,
    mut heat: ResMut<FightHeat>,
    fighters: Query<
        (
            Entity,
            &Position,
            &Owner,
            &Health,
            Option<Unit>,
            Option<(&AttackStats, &AttackTypeMarker)>,
        ),
        Without<Dead>,
    >,
    shots: Query<(&Position, Option<&ProjectileKind>), Added<Projectile>>,
    mut landed: MessageReader<ProjectileHit>,
    mut before: Local<EntityHashMap<(u32, f32)>>,
    mut last_alarm: Local<f32>,
) {
    let view = ears.view();
    let mut now = EntityHashMap::default();
    now.reserve(before.len());
    let mut attacked_out_of_view = None;
    for (entity, pos, owner, health, unit, attack) in &fighters {
        let cooldown = attack.map_or(0, |(stats, _)| stats.cooldown_remaining);
        let hp = health.current.to_num::<f32>();
        now.insert(entity, (cooldown, hp));
        let Some(&(old_cooldown, old_hp)) = before.get(&entity) else { continue };
        let (swung, hurt) = (cooldown > old_cooldown, hp < old_hp - 0.01);
        if !swung && !hurt || ears.fogged(pos.world) {
            continue;
        }
        let at = drawn_at(pos.world);
        let near = view.is_none_or(|v| v.place(at).is_some());
        if near {
            heat.add(1.0);
        }
        if swung
            && let (Some(unit), Some((_, marker))) = (unit, attack)
            && marker.attack_type == AttackType::Melee
        {
            let (sound, rate) = swing(unit.0.kind, animal(unit));
            sounds.write(PlaySound::new(sound).at(at).rate(rate));
        }
        if hurt {
            sounds.write(PlaySound::new(Sound::Hit).at(at));
            let seen = view.is_none_or(|v| {
                let from = ((at - v.centre) / v.half).abs();
                from.x < 1.05 && from.y < 1.05
            });
            if owner.player_id == LOCAL_PLAYER && !seen {
                attacked_out_of_view = Some(pos.world);
            }
        }
    }
    *before = now;

    for (pos, kind) in &shots {
        if ears.fogged(pos.world) {
            continue;
        }
        let (sound, rate) = match kind.copied().unwrap_or_default() {
            ProjectileKind::Spit => (Sound::Spit, 1.0),
            ProjectileKind::LaserBeam => (Sound::Laser, 1.0),
            ProjectileKind::SonicWave => (Sound::Sonic, 1.0),
            ProjectileKind::MechShot => (Sound::Shot, 1.0),
            ProjectileKind::Explosive => (Sound::Shot, 0.75),
            ProjectileKind::Generic => (Sound::Shot, 1.3),
        };
        sounds.write(PlaySound::new(sound).at(drawn_at(pos.world)).rate(rate));
    }
    for hit in landed.read() {
        if ears.fogged(hit.position) {
            continue;
        }
        let sound = match hit.kind {
            ProjectileKind::Spit => Sound::Splat,
            ProjectileKind::LaserBeam | ProjectileKind::SonicWave => Sound::Zap,
            ProjectileKind::Explosive | ProjectileKind::MechShot => Sound::Explosion,
            ProjectileKind::Generic => continue, // the health that drops says it
        };
        sounds.write(PlaySound::new(sound).at(drawn_at(hit.position)));
    }

    if let Some(at) = attacked_out_of_view {
        // A lone scout is not worth the same noise as an army.
        let foes = fighters.iter().filter(|(.., owner, _, unit, _)| {
            owner.player_id != LOCAL_PLAYER && unit.is_some_and(|u| !u.0.kind.is_worker())
        });
        let many = foes.filter(|(_, pos, ..)| pos.world.distance_squared(at) < Fixed::from_num(NEAR_A_HIT * NEAR_A_HIT)).count();
        let sound = if many >= A_LOT { Sound::Alarm } else { Sound::Warning };
        let t = time.elapsed_secs();
        if t - *last_alarm > 12.0 || *last_alarm == 0.0 {
            *last_alarm = t;
            sounds.write(PlaySound::new(sound));
        }
    }
}

fn deaths(
    mut sounds: Sounds,
    ears: Ears,
    units: Query<(Unit, &Position), Added<Dead>>,
    buildings: Query<&Position, (Added<Dead>, With<Building>)>,
) {
    for (unit, pos) in &units {
        if ears.fogged(pos.world) {
            continue;
        }
        sounds.write(PlaySound::new(Sound::Death(animal(unit))).at(drawn_at(pos.world)));
    }
    for pos in &buildings {
        if !ears.fogged(pos.world) {
            sounds.write(PlaySound::new(Sound::Collapse).at(drawn_at(pos.world)));
        }
    }
}

fn tricks(mut sounds: Sounds, ears: Ears, mut events: MessageReader<TrickShown>) {
    for trick in events.read() {
        if ears.fogged(trick.at) && ears.fogged(trick.from) {
            continue;
        }
        let (sound, rate) = match trick.what {
            Shown::FurThrown => (Sound::Hairball, 1.0),
            Shown::FurGone => (Sound::FurGone, 1.0),
            Shown::FruitFalls => (Sound::Whistle, 1.0),
            Shown::FruitLands => (Sound::Melon, 1.0),
            Shown::Tagged => (Sound::Tag, 1.0),
            // Nobody hears where the other side buries one.
            Shown::TrapLaid if trick.by != LOCAL_PLAYER => continue,
            Shown::TrapLaid => (Sound::Bury, 1.0),
            Shown::TrapSprung => (Sound::Explosion, 0.9),
            Shown::Overridden => (Sound::Override, 1.0),
            Shown::Returned => (Sound::Override, 0.7),
            Shown::Barrage => (Sound::Barrage, 1.0),
        };
        let at = if trick.what == Shown::Barrage { trick.from } else { trick.at };
        sounds.write(PlaySound::new(sound).at(drawn_at(at)).rate(rate));
    }
}

/// Those that are not aimed have no sound of their own: one by what they do to
/// whoever is near.
fn plain_tricks(mut sounds: Sounds, ears: Ears, mut done: MessageReader<TrickDone>, places: Query<&Position>) {
    for trick in done.read().filter(|t| t.on && aim_of(t.trick) == Aim::Here) {
        let Ok(at) = places.get(trick.by) else { continue };
        let (sound, rate) = match strikes(trick.trick).first() {
            Some(Strike::Hurts { .. }) => (Sound::Explosion, 1.35),
            Some(Strike::Pushes { .. }) => (Sound::Thump, 0.8),
            Some(Strike::Puts { effect: StatusEffectId::Stunned, .. }) => (Sound::Zap, 0.8),
            Some(Strike::Puts { .. }) => (Sound::Sonic, 0.75),
            Some(Strike::Shows { .. }) => (Sound::Sonic, 1.5),
            None => continue, // whoever does it has answered the order
        };
        if !ears.fogged(at.world) {
            sounds.write(PlaySound::new(sound).at(drawn_at(at.world)).rate(rate));
        }
    }
}

// ------------------------------------------------------------------ the base

fn base(
    mut sounds: Sounds,
    clock: Res<SimClock>,
    resources: Res<PlayerResources>,
    placed: Query<&Owner, Added<UnderConstruction>>,
    mut finished: RemovedComponents<UnderConstruction>,
    buildings: Query<&Owner, (With<Building>, Without<Dead>)>,
    new_units: Query<(&Position, &Owner), Added<UnitType>>,
    makers: Query<(&Position, &Owner), With<ProductionQueue>>,
    workers: Query<(Entity, &Gathering, &Position, &Owner)>,
    mut carried: Local<EntityHashMap<u32>>,
    mut upgrades: Local<usize>,
) {
    // What stands there when a mission begins was not built just now.
    let begun = clock.tick > 5;
    let mine = |owner: &Owner| owner.player_id == LOCAL_PLAYER;
    if begun && placed.iter().any(mine) {
        sounds.write(PlaySound::new(Sound::Placed));
    }
    if finished.read().any(|e| buildings.get(e).is_ok_and(mine)) {
        sounds.write(PlaySound::new(Sound::Built));
    }
    let stepped_out = |(pos, owner): (&Position, &Owner)| {
        mine(owner)
            && makers.iter().any(|(at, whose)| mine(whose) && at.world.to_grid() == pos.world.to_grid())
    };
    if begun && new_units.iter().any(stepped_out) {
        sounds.write(PlaySound::new(Sound::UnitReady));
    }

    let mut now = EntityHashMap::default();
    for (entity, gathering, pos, owner) in &workers {
        if !mine(owner) {
            continue;
        }
        now.insert(entity, gathering.carried_amount);
        if gathering.carried_amount == 0 && carried.get(&entity).is_some_and(|had| *had > 0) {
            sounds.write(PlaySound::new(Sound::Delivered).at(drawn_at(pos.world)));
        }
    }
    *carried = now;

    let known = resources.players.get(LOCAL_PLAYER as usize).map_or(0, |p| p.completed_upgrades.len());
    if begun && known > *upgrades {
        sounds.write(PlaySound::new(Sound::Researched));
    }
    *upgrades = known;
}

// ------------------------------------------------------------------ the mission

/// What of a mission was already announced.
#[derive(Default, Clone, Copy, PartialEq)]
struct Announced {
    generation: u64,
    objectives: usize,
    playing: bool,
    skirmish_over: bool,
}

fn news(
    mut sounds: Sounds,
    campaign: Res<CampaignState>,
    game: Res<GameState>,
    mut late: MessageReader<TimeLimitWarningEvent>,
    mut was: Local<Announced>,
) {
    let winner = match *game {
        GameState::Victory { winner } => Some(winner),
        _ => None,
    };
    let now = Announced {
        generation: campaign.mission_generation,
        objectives: campaign.objective_status.iter().filter(|o| o.completed).count(),
        playing: campaign.phase == CampaignPhase::InMission,
        skirmish_over: winner.is_some(),
    };
    if late.read().count() > 0 {
        sounds.write(PlaySound::new(Sound::Warning));
    }
    if now == *was {
        return;
    }
    let same_mission = now.generation == was.generation;
    let ended = same_mission && was.playing && campaign.phase == CampaignPhase::Debriefing;
    let result = match winner {
        Some(winner) if !was.skirmish_over => Some(winner == LOCAL_PLAYER),
        // A scene that only leads into the next one has no winner.
        _ if ended && !skips_debrief(&campaign) => {
            campaign.last_mission_result.map(|r| r == MissionResult::Victory)
        }
        _ => None,
    };
    if let Some(won) = result {
        sounds.write(PlaySound::new(if won { Sound::Victory } else { Sound::Defeat }));
    } else if same_mission && now.objectives > was.objectives && now.playing {
        sounds.write(PlaySound::new(Sound::Objective));
    }
    *was = now;
}

// ------------------------------------------------------------------ words

/// Gibberish for the dialogue line being typed: a syllable for each vowel, as
/// fast as that speaker talks.
fn dialogue(
    mut sounds: Sounds,
    time: Res<Time<Real>>,
    state: Res<DialogueState>,
    mut read: Local<(usize, usize)>,
    mut last: Local<f32>,
    mut open: Local<bool>,
) {
    let line = state.queue.get(state.current_index).filter(|_| state.active);
    let Some(line) = line else {
        *open = false;
        *read = (0, 0);
        return;
    };
    if !*open {
        *open = true;
        *read = (0, 0);
        if line.voice_style == VoiceStyle::AiVoice {
            sounds.write(PlaySound::new(Sound::Radio));
        }
    }
    let seen = if read.0 == state.current_index { read.1.min(state.chars_revealed) } else { 0 };
    let fresh = state.chars_revealed - seen;
    *read = (state.current_index, state.chars_revealed);
    if fresh == 0 || skipped(fresh, &time) {
        return;
    }
    let (talker, rate) = Talker::of(&line.speaker);
    let now = time.elapsed_secs();
    if now - *last < syllable(talker) {
        return;
    }
    if let Some(vowel) = line.text.chars().skip(seen).take(fresh).find_map(Vowel::of) {
        *last = now;
        let rate = if line.voice_style == VoiceStyle::Shout { rate * 1.12 } else { rate };
        sounds.write(PlaySound::new(Sound::Talk(talker, vowel)).rate(rate));
    }
}

/// Text that appears faster than it is typed was skipped by the reader.
fn skipped(letters: usize, time: &Time<Real>) -> bool {
    letters as f32 > 4.0 + 80.0 * time.delta_secs()
}

/// Seconds a speaker needs for a syllable.
fn syllable(talker: Talker) -> f32 {
    match talker {
        Talker::Sage | Talker::Glass => 0.15,
        Talker::Low | Talker::Frog | Talker::Whisper => 0.12,
        Talker::Eager | Talker::Mouse => 0.075,
        _ => 0.095,
    }
}

/// Lines over heads and in the bar appear whole; whoever says one mumbles its
/// first vowels.
fn bubbles(
    mut sounds: Sounds,
    time: Res<Time<Real>>,
    explore: Res<ExploreState>,
    air: Res<Air>,
    mut on_air: Local<u64>,
    mut heard: Local<Vec<Arc<str>>>,
    mut mumbling: Local<Option<(Talker, f32, Vec<Vowel>, f32)>>,
) {
    let shown = || explore.says.iter().filter(|b| b.shown());
    heard.retain(|text| shown().any(|b| *b.text == **text));
    for bubble in shown() {
        if heard.iter().any(|text| **text == *bubble.text) {
            continue;
        }
        heard.push(bubble.text.as_str().into());
        let (talker, rate) = Talker::of(&bubble.speaker);
        let mut vowels: Vec<Vowel> = bubble.text.chars().filter_map(Vowel::of).take(9).collect();
        vowels.reverse();
        *mumbling = Some((talker, rate, vowels, 0.0));
    }
    if let Some(line) = air.line().filter(|_| air.number != *on_air) {
        *on_air = air.number;
        let (talker, rate) = Talker::of(&line.speaker);
        let mut vowels: Vec<Vowel> = line.text.chars().filter_map(Vowel::of).take(6).collect();
        vowels.reverse();
        *mumbling = Some((talker, rate, vowels, 0.0));
    }
    let Some((talker, rate, vowels, next)) = mumbling.as_mut() else { return };
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + syllable(*talker) * 1.15;
    match vowels.pop() {
        Some(vowel) => {
            sounds.write(PlaySound::new(Sound::Talk(*talker, vowel)).rate(*rate));
        }
        None => *mumbling = None,
    }
}
