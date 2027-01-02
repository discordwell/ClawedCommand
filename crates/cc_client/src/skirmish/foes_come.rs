//! Says so when somebody is on the way to the player's base, while there is
//! still time to gather: Le Chat hears them, each army by its own noise, rings
//! walk over the small map, the goal line counts an army and says from where,
//! and a raid has its notice. So nobody has to read what Le Chat says.

use std::collections::HashSet;

use bevy::prelude::*;

use cc_core::components::{AttackMoveTarget, Building, Dead, Faction, Owner, Position, UnitType};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::terrain::FactionId;
use cc_sim::ai::fsm::{AiDifficulty, faction_map};
use cc_sim::ai::head_start::as_good_as;
use cc_sim::campaign::air::{self, Air};
use cc_sim::campaign::front::{Marcher, Marches};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::Manner;
use cc_sim::resources::{GameState, MapResource, SimClock, SpawnPositions};
use cc_sim::systems::production_system::before_the_house;
use cc_voice::words::field::Side;

use super::{SkirmishSetup, Turns};
use crate::LOCAL_PLAYER;
use crate::audio::{PlaySound, Sound};
use crate::renderer::minimap::{FOES, MinimapPings};
use crate::ui::under_attack::{Loss, Losses};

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
    /// "north"
    pub from: &'static str,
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
/// One reads it while the fingers are busy: 64 letters at most.
fn noise(faction: Faction) -> &'static [&'static str] {
    match faction {
        Faction::CatGpt | Faction::Neutral => &[
            "It's too quiet in the {from}. That's cats.",
            "{many} cats, from the {from}. They'll deny it.",
            "I hear purring from the {from}. {many} motors.",
            "Something fell off a table in the {from}. Cats.",
        ],
        Faction::TheClawed => &[
            "Tiny feet, from the {from}. Far too many.",
            "{many} mice from the {from}. I was hungry until I counted.",
            "The grass squeaks in the {from}, and it comes closer.",
        ],
        Faction::SeekersOfTheDeep => &[
            "The ground hums. Badgers, from the {from}.",
            "My water bowl shakes. Something walks in the {from}.",
            "Thunder in the {from}. No. {many} badgers.",
            "{many} badgers from the {from}. Slow. They always arrive.",
        ],
        Faction::TheMurder => &[
            "The sky in the {from} just went dark. It has beaks.",
            "{many} crows from the {from}. They brought opinions.",
            "That cloud in the {from} is cawing.",
        ],
        Faction::Llama => &[
            "Every bin in the {from} just fell over.",
            "I smell old pizza from the {from}. An army of it.",
            "{many} raccoons from the {from}. Hide the cutlery.",
            "It rattles in the {from}. They brought the kitchen.",
        ],
        Faction::Croak => &[
            "It croaks in the {from}. In step.",
            "{many} frogs from the {from}. Not for the flies.",
            "The puddles in the {from} are moving this way.",
            "Splash, splash, splash. Frogs, from the {from}.",
        ],
    }
}

const RAID: [&str; 4] = [
    "{many} {beasts} from the {from}. They want our workers.",
    "{many} {beasts} from the {from}. I could take them. I won't.",
    "{many} {beasts} from the {from}. No army. A bad habit.",
    "Small trouble from the {from}: {many} {beasts}.",
];
const RAID_OF_ONE: [&str; 2] =
    ["One comes alone from the {from}. Brave, or lost.", "A single visitor from the {from}. Somebody lost a bet."];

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
    mut air: ResMut<Air>,
    (mut turns, mut notices): (ResMut<Turns>, ResMut<Losses>),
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
        (true, Told::Nothing | Told::Raid) => Some((turns.next("army", noise(setup.enemy)), Sound::Alarm)),
        (false, Told::Nothing) if many == 1 => Some((turns.next("one", &RAID_OF_ONE), Sound::Warning)),
        (false, Told::Nothing) => Some((turns.next("raid", &RAID), Sound::Warning)),
        _ => None,
    };
    if let Some((line, sound)) = line {
        air.hear(&[air::line("Le Chat", capital(&fill(line)))], Manner::Shout);
        sounds.write(PlaySound::new(sound));
        if !army {
            // An army stands in the goal line, this only here.
            let who = if many == 1 { "one of them".into() } else { format!("{many} {}", beasts(setup.enemy)) };
            let told = format!("Raid: {who} from the {from}");
            notices.0.push(Loss { told, at: WorldPos::from_grid(first), good: false });
        }
        way.told = if army { Told::Army } else { Told::Raid };
        way.next_ring = 0.0;
    }
    way.army = army.then(|| {
        let houses = houses.iter().map(|at| at.world.to_grid());
        let meet_at = before_the_house(&map.map, home, FactionId::for_player(LOCAL_PLAYER), houses, std::iter::empty());
        Army { many, from, meet_at: meet_at.unwrap_or(home) }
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
