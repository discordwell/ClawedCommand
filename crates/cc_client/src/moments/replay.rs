//! The best moment once more, moving. While a battle runs only places are
//! remembered, ten times a second. At the end, when the simulation stands still,
//! everybody leaves the map and stand-ins with the same components play it again;
//! the game draws them as it draws anybody.

use std::collections::{HashMap, HashSet, VecDeque};

use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_core::components::{
    AttackStats, AttackTarget, AttackTypeMarker, Backdrop, Building, Dead, Downed, GridCell, Health, HeroIdentity,
    Look, Owner, Position, Projectile, ProjectileKind, UnitType, Velocity,
};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{GameState, SimClock};

use super::watch::SECOND;

/// So much is kept before and after the best moment.
const BEFORE: u64 = 32;
pub const AFTER: u64 = 14;

/// One of them in one step of the simulation.
#[derive(Clone, Copy)]
struct Mark {
    who: Entity,
    at: WorldPos,
    health: Fixed,
    cooldown: u32,
    foe: Option<Entity>,
    down: Option<Downed>,
}

#[derive(Clone)]
struct Step {
    tick: u64,
    marks: Vec<Mark>,
}

/// What does not change about them.
#[derive(Clone, Copy)]
enum Actor {
    Unit {
        unit: UnitType,
        owner: Owner,
        stats: AttackStats,
        full: Fixed,
        hero: Option<HeroIdentity>,
        look: Option<Look>,
        fights: Option<AttackTypeMarker>,
    },
    House { house: Building, owner: Owner, full: Fixed },
    Shot { shot: Projectile, kind: ProjectileKind },
}

/// A piece of the battle that can be played again.
#[derive(Clone, Default)]
pub struct Clip {
    steps: Vec<Step>,
    cast: HashMap<Entity, Actor>,
    /// Steps without anything new after them: the battle was over, and what fell last still falls.
    rest: usize,
}

impl Clip {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// The last seconds of the battle that runs.
#[derive(Resource, Default)]
pub struct Tape {
    steps: VecDeque<Step>,
    /// Everybody in them, and when they were last seen.
    cast: HashMap<Entity, (Actor, u64)>,
    tick: u64,
}

/// Steps on the tape: a picture may come a moment after what it shows.
const LENGTH: u64 = BEFORE + AFTER + 2 * SECOND;

impl Tape {
    /// The seconds around this tick, as far as they are known.
    pub fn around(&self, tick: u64) -> Clip {
        let wanted = tick.saturating_sub(BEFORE)..=tick + AFTER;
        Clip {
            steps: self.steps.iter().filter(|s| wanted.contains(&s.tick)).cloned().collect(),
            cast: self.cast.iter().map(|(who, (actor, _))| (*who, *actor)).collect(),
            rest: (tick + AFTER).saturating_sub(self.tick) as usize,
        }
    }
}

type Anybody<'a> = (
    Entity,
    &'a Position,
    Option<(&'a Owner, &'a Health)>,
    (Option<&'a UnitType>, Option<&'a HeroIdentity>, Option<&'a Look>),
    Option<&'a Building>,
    Option<(&'a Projectile, &'a ProjectileKind)>,
    (Option<&'a AttackStats>, Option<&'a AttackTypeMarker>, Option<&'a AttackTarget>, Option<&'a Downed>),
);

/// Whoever and whatever a battle moves: units, houses and shots.
type Moves = (Or<(With<UnitType>, With<Building>, With<Projectile>)>, Without<Dead>, Without<Backdrop>);

/// After every step of the simulation.
pub fn record(clock: Res<SimClock>, mut tape: ResMut<Tape>, all: Query<Anybody, (Moves, Without<StandIn>)>) {
    if clock.tick == tape.tick {
        return;
    }
    if clock.tick < tape.tick {
        *tape = Tape::default();
    }
    tape.tick = clock.tick;
    // The oldest step gives its memory to the newest.
    let old = if tape.steps.len() as u64 > LENGTH { tape.steps.pop_front() } else { None };
    let mut marks = old.map(|s| s.marks).unwrap_or_default();
    marks.clear();
    for (who, at, body, (unit, hero, look), house, shot, (attack, fights, target, down)) in &all {
        marks.push(Mark {
            who,
            at: at.world,
            health: body.map_or(Fixed::ZERO, |(_, h)| h.current),
            cooldown: attack.map_or(0, |a| a.cooldown_remaining),
            foe: target.and_then(|t| Entity::try_from_bits(t.target.0)),
            down: down.copied(),
        });
        if let Some((_, seen)) = tape.cast.get_mut(&who) {
            *seen = clock.tick;
            continue;
        }
        let actor = match (body, unit, house, shot) {
            (Some((owner, health)), Some(unit), ..) => attack.map(|stats| Actor::Unit {
                unit: *unit,
                owner: *owner,
                stats: *stats,
                full: health.max,
                hero: hero.copied(),
                look: look.copied(),
                fights: fights.copied(),
            }),
            (Some((owner, health)), _, Some(house), _) => {
                Some(Actor::House { house: *house, owner: *owner, full: health.max })
            }
            (.., Some((shot, kind))) => Some(Actor::Shot { shot: *shot, kind: *kind }),
            _ => None,
        };
        if let Some(actor) = actor {
            tape.cast.insert(who, (actor, clock.tick));
        }
    }
    tape.steps.push_back(Step { tick: clock.tick, marks });
    // Every shot is somebody of its own.
    if clock.tick % (10 * SECOND) == 0 {
        tape.cast.retain(|_, (_, seen)| *seen + LENGTH >= clock.tick);
    }
}

/// Plays somebody of the clip.
#[derive(Component)]
pub struct StandIn;

/// The clip that plays, and how far it is.
#[derive(Resource, Default)]
pub struct Stage {
    clip: Clip,
    at: usize,
    /// Steps to wait before it begins to move.
    pub hold: u32,
    players: HashMap<Entity, Entity>,
}

impl Stage {
    pub fn play(clip: Clip, hold: u32) -> Self {
        Self { clip, hold, ..default() }
    }

    pub fn is_over(&self) -> bool {
        self.at >= self.clip.steps.len() + self.clip.rest
    }
}

/// The real ones make room: the battle is over, and the next one brings its own.
pub fn clear_the_stage(mut commands: Commands, all: Query<Entity, (Moves, Without<StandIn>)>) {
    for entity in &all {
        commands.entity(entity).despawn();
    }
}

fn come_on(commands: &mut Commands, actor: &Actor, mark: &Mark) -> Entity {
    let mut player =
        commands.spawn((StandIn, Position { world: mark.at }, GridCell { pos: mark.at.to_grid() }, Velocity::zero()));
    match *actor {
        Actor::Unit { unit, owner, stats, full, hero, look, fights } => {
            player.insert((unit, owner, stats, Health { current: mark.health, max: full }));
            if let Some(hero) = hero {
                player.insert(hero);
            }
            if let Some(look) = look {
                player.insert(look);
            }
            if let Some(fights) = fights {
                player.insert(fights);
            }
        }
        Actor::House { house, owner, full } => {
            player.insert((house, owner, Health { current: mark.health, max: full }));
        }
        Actor::Shot { shot, kind } => {
            player.insert((shot, kind));
        }
    }
    player.id()
}

/// The clip plays while its battle is over. The next one clears the map before
/// it takes the clip away, and a step may fall in between.
pub fn still_over(game: Res<GameState>, campaign: Res<CampaignState>) -> bool {
    super::over(&game, &campaign).is_some()
}

/// One step of the clip, as often as the simulation would make one.
pub fn act(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut players: Query<
        (&mut Position, &mut GridCell, &mut Velocity, Option<&mut Health>, Option<&mut AttackStats>, Has<Projectile>),
        With<StandIn>,
    >,
) {
    let stage = &mut *stage;
    if stage.is_over() {
        return;
    }
    let Some(step) = stage.clip.steps.get(stage.at) else {
        stage.at += 1;
        return;
    };
    for mark in &step.marks {
        let Some(actor) = stage.clip.cast.get(&mark.who) else { continue };
        let player = *stage.players.entry(mark.who).or_insert_with(|| come_on(&mut commands, actor, mark));
        let Ok((mut at, mut cell, mut velocity, health, stats, _)) = players.get_mut(player) else { continue };
        (velocity.dx, velocity.dy) = (mark.at.x - at.world.x, mark.at.y - at.world.y);
        at.world = mark.at;
        cell.pos = mark.at.to_grid();
        // What changes here counts as a blow.
        if let Some(mut health) = health.filter(|h| h.current != mark.health) {
            health.current = mark.health;
        }
        if let Some(mut stats) = stats {
            stats.cooldown_remaining = mark.cooldown;
            match mark.foe.and_then(|foe| stage.players.get(&foe)) {
                Some(foe) => commands.entity(player).insert(AttackTarget { target: EntityId::from_entity(*foe) }),
                None => commands.entity(player).remove::<AttackTarget>(),
            };
            match mark.down {
                Some(down) => commands.entity(player).insert(down),
                None => commands.entity(player).remove::<Downed>(),
            };
        }
    }
    let here: HashSet<Entity> = step.marks.iter().map(|m| m.who).collect();
    stage.players.retain(|who, player| {
        let stays = here.contains(who);
        if !stays {
            match players.get(*player) {
                Ok((.., true)) => commands.entity(*player).despawn(),
                Ok(_) => {
                    commands.entity(*player).insert(Dead);
                }
                // The next battle has begun and everybody was sent off.
                Err(_) => {}
            }
        }
        stays
    });
    if stage.hold > 0 {
        stage.hold -= 1;
    } else {
        stage.at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::components::BuildingKind;
    use cc_core::math::FIXED_ONE;

    /// Regression: RETRY or NEXT MISSION while the clip still played froze the
    /// game. Who had been cleared away for the new mission was told to fall.
    #[test]
    fn a_clip_survives_that_its_players_are_cleared_away() {
        let mut app = App::new();
        app.add_systems(Update, act);
        let who = app.world_mut().spawn_empty().id();
        let house = Actor::House {
            house: Building { kind: BuildingKind::CatTree },
            owner: Owner { player_id: 1 },
            full: FIXED_ONE,
        };
        let here = Mark {
            who,
            at: WorldPos::new(FIXED_ONE, FIXED_ONE),
            health: FIXED_ONE,
            cooldown: 0,
            foe: None,
            down: None,
        };
        let clip = Clip {
            steps: vec![Step { tick: 1, marks: vec![here] }, Step { tick: 2, marks: Vec::new() }],
            cast: HashMap::from([(who, house)]),
            rest: 0,
        };
        app.insert_resource(Stage::play(clip, 0));
        app.update();
        let players: Vec<Entity> =
            app.world_mut().query_filtered::<Entity, With<StandIn>>().iter(app.world()).collect();
        assert_eq!(players.len(), 1);
        app.world_mut().despawn(players[0]);
        app.update();
        assert!(app.world().resource::<Stage>().is_over());
    }
}
