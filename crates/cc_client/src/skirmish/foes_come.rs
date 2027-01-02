//! Says so when somebody is on the way to the player's base, while there is
//! still time to gather: Le Chat hears them, each army by its own noise, rings
//! walk over the small map, and the goal line counts an army.

use std::collections::HashSet;

use bevy::prelude::*;

use cc_core::components::{AttackMoveTarget, Building, Dead, Faction, Owner, Position, UnitType};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::terrain::FactionId;
use cc_sim::ai::fsm::{AiDifficulty, faction_map};
use cc_sim::ai::head_start::as_good_as;
use cc_sim::campaign::front::{Marcher, Marches};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{GameState, MapResource, SimClock, SpawnPositions};
use cc_sim::systems::production_system::before_the_house;
use cc_voice::words::field::Side;
use cc_voice::words::world::LeChat;

use super::{SkirmishSetup, Turns};
use crate::LOCAL_PLAYER;
use crate::audio::{PlaySound, Sound};
use crate::renderer::minimap::{FOES, MinimapPings};

/// Fighters as good as so many cats are an army and no raid.
const AN_ARMY: u32 = 5;
/// Who is this near to the house is there and no longer on the way, in tiles.
const THERE: f32 = 11.0;
/// Seconds between two looks, and between two rings on the small map.
const LOOK_SECS: f32 = 0.5;
const RING_SECS: f32 = 1.5;

/// The enemies on their way to the player.
#[derive(Resource, Default)]
pub struct OnTheWay {
    pub army: Option<Army>,
    told: Told,
    /// Who was sent at the player.
    who: HashSet<Entity>,
    next_look: f32,
    next_ring: f32,
}

/// What was said of those who are on the way now.
#[derive(Default, Clone, Copy, PartialEq, PartialOrd)]
enum Told {
    #[default]
    Nothing,
    Raid,
    Army,
}

#[derive(Clone, Copy)]
pub struct Army {
    pub many: usize,
    /// A good place to meet them.
    pub meet_at: GridPos,
}

/// What they are called.
pub fn beasts(faction: Faction) -> &'static str {
    match faction {
        Faction::CatGpt | Faction::Neutral => "cats",
        Faction::TheClawed => "mice",
        Faction::SeekersOfTheDeep => "badgers",
        Faction::TheMurder => "crows",
        Faction::Llama => "raccoons",
        Faction::Croak => "frogs",
    }
}

/// How an army sounds from afar. `{from}` is a direction, `{many}` a number.
fn noise(faction: Faction) -> [&'static str; 4] {
    match faction {
        Faction::CatGpt | Faction::Neutral => [
            "It is quiet in the {from}. Too quiet. That's cats. An army of them.",
            "I hear purring from the {from}. {many} motors. They are coming.",
            "{many} cats, from the {from}. They will deny it.",
            "Somebody in the {from} just pushed a whole forest off a table. They are coming.",
        ],
        Faction::TheClawed => [
            "I hear feet. Tiny feet. Far too many. From the {from}.",
            "The grass in the {from} is squeaking, and it comes closer.",
            "{many} mice, from the {from}. I was hungry until I counted them.",
            "Something small is coming from the {from}. {many} times.",
        ],
        Faction::SeekersOfTheDeep => [
            "The ground hums. Badgers. From the {from}.",
            "My water bowl shakes. Something heavy walks in step in the {from}.",
            "{many} badgers, from the {from}. They take their time. They always arrive.",
            "I thought it was thunder. It's {many} badgers from the {from}.",
        ],
        Faction::TheMurder => [
            "I hear wings. Many wings. From the {from}.",
            "The sky in the {from} just went dark. It has beaks.",
            "{many} crows, from the {from}. They brought opinions.",
            "That cloud in the {from} is cawing. It's an army.",
        ],
        Faction::Llama => [
            "Somebody knocks over every bin on the way here. From the {from}.",
            "I smell old pizza from the {from}. A whole army of it.",
            "{many} raccoons, from the {from}. Hide the cutlery.",
            "It rattles in the {from}. {many} raccoons, and they brought the kitchen.",
        ],
        Faction::Croak => [
            "It croaks in the {from}. In step.",
            "Splash, splash, splash. An army of frogs, from the {from}.",
            "The puddles in the {from} are moving this way. All {many}.",
            "{many} frogs, from the {from}. They are not here for the flies.",
        ],
    }
}

const RAID: [&str; 5] = [
    "Visitors from the {from}. {many} {beasts}. They want our workers.",
    "{many} {beasts} sneak along in the {from}. Only {many}. I could take them. I won't.",
    "Somebody from the {from} is after our workers. {many} {beasts}.",
    "{many} {beasts} from the {from}. That's no army, that's a bad habit.",
    "Small trouble from the {from}: {many} {beasts}.",
];
const RAID_OF_ONE: [&str; 2] =
    ["One of them comes alone from the {from}. Brave, or lost.", "A single visitor from the {from}. Somebody lost a bet."];

#[allow(clippy::too_many_arguments)]
pub fn hear_them_come(
    time: Res<Time>,
    clock: Res<SimClock>,
    (game, campaign): (Res<GameState>, Res<CampaignState>),
    setup: Res<SkirmishSetup>,
    spawns: Res<SpawnPositions>,
    map: Res<MapResource>,
    marches: Res<Marches>,
    foes: Query<(Entity, &Position, &Owner, &UnitType, Option<&Marcher>, Option<&AttackMoveTarget>), Without<Dead>>,
    houses: Query<&Position, (With<Building>, Without<Dead>)>,
    mut way: ResMut<OnTheWay>,
    mut le_chat: ResMut<LeChat>,
    mut turns: ResMut<Turns>,
    mut pings: Option<ResMut<MinimapPings>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let plays = *game == GameState::Playing && campaign.phase == CampaignPhase::Inactive;
    if !plays || clock.tick < 10 {
        *way = OnTheWay::default();
        return;
    }
    way.next_look -= time.delta_secs();
    way.next_ring -= time.delta_secs();
    if way.next_look > 0.0 {
        return;
    }
    way.next_look = LOOK_SECS;
    let house = |mine: bool| spawns.positions.iter().find(|(p, _)| (*p == LOCAL_PLAYER) == mine).map(|(_, at)| *at);
    let (Some(home), Some(nest)) = (house(true), house(false)) else { return };
    let far = |a: GridPos, b: GridPos| ((a.x - b.x) as f32).hypot((a.y - b.y) as f32);
    let sent_here = |goal: GridPos| far(goal, home) * 1.5 < far(goal, nest);
    let mut coming: Vec<(Entity, GridPos)> = Vec::new();
    for (foe, at, owner, unit, marcher, sent) in &foes {
        let knew = way.who.contains(&foe);
        let sent = marcher.and_then(|m| marches.goal(m)).or(sent.map(|s| s.target));
        if owner.player_id != LOCAL_PLAYER && !unit.kind.is_worker() && (knew || sent.is_some_and(sent_here)) {
            coming.push((foe, at.world.to_grid()));
        }
    }
    way.who = coming.iter().map(|(foe, _)| *foe).collect();
    let many = coming.len();
    let on_the_way = coming.iter().map(|(_, at)| *at).filter(|at| far(*at, home) > THERE);
    let Some(first) = on_the_way.min_by(|a, b| far(*a, home).total_cmp(&far(*b, home))) else {
        (way.army, way.told) = (None, Told::Nothing);
        return;
    };
    let army = many >= as_good_as(AN_ARMY, &faction_map(setup.enemy));
    // On hard one hears them when they are half way.
    if setup.difficulty == AiDifficulty::Hard && far(first, home) > far(first, nest) {
        return;
    }
    let from = Side::of(home, first).map_or("north", Side::word);
    let fill = |line: &str| {
        line.replace("{from}", from).replace("{many}", &number(many)).replace("{beasts}", beasts(setup.enemy))
    };
    let line = match (army, way.told) {
        (true, Told::Nothing | Told::Raid) => Some((turns.next("army", &noise(setup.enemy)), Sound::Alarm)),
        (false, Told::Nothing) if many == 1 => Some((turns.next("one", &RAID_OF_ONE), Sound::Warning)),
        (false, Told::Nothing) => Some((turns.next("raid", &RAID), Sound::Warning)),
        _ => None,
    };
    if let Some((line, sound)) = line {
        le_chat.speak_up(capital(&fill(line)));
        sounds.write(PlaySound::new(sound));
        way.told = if army { Told::Army } else { Told::Raid };
        way.next_ring = 0.0;
    }
    way.army = army.then(|| {
        let houses = houses.iter().map(|at| at.world.to_grid());
        let meet_at = before_the_house(&map.map, home, FactionId::for_player(LOCAL_PLAYER), houses, std::iter::empty());
        Army { many, meet_at: meet_at.unwrap_or(home) }
    });
    if let Some(pings) = pings.as_mut().filter(|_| (army || line.is_some()) && way.next_ring <= 0.0) {
        way.next_ring = RING_SECS;
        pings.add(WorldPos::from_grid(first), FOES);
    }
}

/// As one says it.
fn number(n: usize) -> String {
    const WORDS: [&str; 21] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
    ];
    WORDS.get(n).map_or_else(|| n.to_string(), |w| (*w).to_string())
}

/// Every sentence begins with a capital, also one with a number in front.
fn capital(line: &str) -> String {
    let mut up = true;
    line.chars()
        .map(|c| {
            let big = if up && c.is_alphabetic() { c.to_ascii_uppercase() } else { c };
            up = matches!(c, '.' | ':') || up && !c.is_alphanumeric();
            big
        })
        .collect()
}
