//! Maps voice transcriptions to RTS GameCommands.
//!
//! Voice grammar: `[unit_selector]* [agent_command] [object] [direction]?`
//! ("hissers attack", "move north", "build a cat tree", "set group two").
//!
//! The default target is all of the player's units. A word in front of the
//! verb that names no units and is no lead-in ("hey", "okay") is a unit name
//! we failed to hear, and so is a second verb ("Hold. Let's gather." for
//! "pawdlers gather"), so the command does nothing rather than widen to every
//! unit.
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::EntityWorldMut;
use bevy::prelude::*;

use cc_core::abilities::AbilityId;
use cc_core::building_stats::building_stats;
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackTarget, Building, ChasingTarget, CursorGridPos, Dead,
    Faction, Gathering, MoveTarget, Owner, Path, Position, ResourceDeposit, StatModifiers,
    UnitKind, UpgradeType, VoiceBuffed,
};
use cc_core::coords::GridPos;
use cc_core::status_effects::{StatusEffectId, StatusEffects, StatusInstance};
use cc_sim::ai::fsm::{FactionMap, faction_map};
use cc_sim::resources::{ControlGroups, MapResource};

use crate::events::{Heard, NOT_CAUGHT, VoiceCommandEvent, VoiceOutcome, VoicePingRequest};
use crate::grammar::VoiceScene;
use crate::normalize::{
    apply_phrases, closest_phrase, closest_word, is_filler, stem_candidates, tokenize,
};

// ---------------------------------------------------------------------------
// Keyword classification
// ---------------------------------------------------------------------------

/// What kind of keyword was recognized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeywordRole {
    /// Agent command — triggers an action (attack, retreat, stop, etc.)
    Agent(AgentAction),
    /// Unit type name — filters target set to this unit kind
    UnitName(UnitKind),
    /// Group selector — modifies target set (all, army, workers, idle, etc.)
    Selector(SelectorKind),
    /// Conjunction — chains selectors (and, with, except, not)
    Conjunction(ConjunctionKind),
    /// Direction — cardinal direction modifier
    Direction(DirectionKind),
    /// Building name — for build/train commands
    Building(BuildingKind),
    /// Self-cast ability keyword (range=ZERO only)
    Ability(AbilityId),
    /// Upgrade category keyword (damage, health, speed)
    Upgrade(UpgradeCategory),
    /// Control group number
    GroupNumber(u8),
    /// Meta command (cancel, help, undo, yes, no)
    Meta(MetaAction),
    /// Intentionally ignored (unknown, silence, unimplemented faction units)
    Ignored,
    /// Unrecognized keyword — not in any match arm
    Unrecognized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    Attack,
    Retreat,
    Move,
    Defend,
    Hold,
    Patrol,
    Gather,
    Scout,
    Build,
    Train,
    Stop,
    Follow,
    Guard,
    Heal,
    Flank,
    Charge,
    Siege,
    Rally,
    UseAbility,
    Select,
    Deselect,
    SetGroup,
    Cancel,
    Research,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorKind {
    All,
    Screen,
    Selected,
    Group,
    Army,
    Workers,
    Idle,
    /// Units within ~10 tiles of the cursor position.
    Nearby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConjunctionKind {
    And,
    With,
    Except,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectionKind {
    North,
    South,
    East,
    West,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingKind {
    Barracks,
    Refinery,
    Tower,
    Box,
    Tree,
    Market,
    Rack,
    Post,
    Supply,   // LitterBox, WarrenExpansion, DeepWarren, NestBox, TrashPile, ReedBed
    Garrison, // CatFlap, Mousehole, BulwarkGate, ThornHedge, DumpsterRelay, TidalGate
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaAction {
    Base,
    Cancel,
    Help,
    Undo,
    Yes,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeCategory {
    Damage,
    Health,
    Speed,
}

/// Spoken unit names, every faction, with the short forms players use. The
/// first entry for a kind is its label in the HUD. "scrounger" and "tunneler"
/// name units in two factions; [`unit_name_matches`] treats those as one.
pub const UNIT_NAMES: &[(&str, UnitKind)] = &[
    // catGPT
    ("pawdler", UnitKind::Pawdler),
    ("pawds", UnitKind::Pawdler),
    ("nuisance", UnitKind::Nuisance),
    ("chonk", UnitKind::Chonk),
    ("fox", UnitKind::FlyingFox),
    ("hisser", UnitKind::Hisser),
    ("yowler", UnitKind::Yowler),
    ("mouser", UnitKind::Mouser),
    ("catnapper", UnitKind::Catnapper),
    ("napper", UnitKind::Catnapper),
    ("sapper", UnitKind::FerretSapper),
    ("mech", UnitKind::MechCommander),
    // The Murder
    ("scrounger", UnitKind::MurderScrounger),
    ("sentinel", UnitKind::Sentinel),
    ("rookclaw", UnitKind::Rookclaw),
    ("magpike", UnitKind::Magpike),
    ("magpyre", UnitKind::Magpyre),
    ("jaycaller", UnitKind::Jaycaller),
    ("jayflicker", UnitKind::Jayflicker),
    ("dusktalon", UnitKind::Dusktalon),
    ("hootseer", UnitKind::Hootseer),
    ("corvus", UnitKind::CorvusRex),
    // Seekers of the Deep
    ("delver", UnitKind::Delver),
    ("ironhide", UnitKind::Ironhide),
    ("cragback", UnitKind::Cragback),
    ("warden", UnitKind::Warden),
    ("sapjaw", UnitKind::Sapjaw),
    ("wardenmother", UnitKind::Wardenmother),
    ("tunneler", UnitKind::SeekerTunneler),
    ("embermaw", UnitKind::Embermaw),
    ("dustclaw", UnitKind::Dustclaw),
    ("gutripper", UnitKind::Gutripper),
    // The Clawed
    ("nibblet", UnitKind::Nibblet),
    ("swarmer", UnitKind::Swarmer),
    ("gnawer", UnitKind::Gnawer),
    ("shrieker", UnitKind::Shrieker),
    ("sparks", UnitKind::Sparks),
    ("quillback", UnitKind::Quillback),
    ("whiskerwitch", UnitKind::Whiskerwitch),
    ("witch", UnitKind::Whiskerwitch),
    ("plaguetail", UnitKind::Plaguetail),
    ("plague", UnitKind::Plaguetail),
    ("marshal", UnitKind::WarrenMarshal),
    // Croak
    ("ponderer", UnitKind::Ponderer),
    ("regeneron", UnitKind::Regeneron),
    ("regen", UnitKind::Regeneron),
    ("broodmother", UnitKind::Broodmother),
    ("brood", UnitKind::Broodmother),
    ("gulper", UnitKind::Gulper),
    ("eftsaber", UnitKind::Eftsaber),
    ("croaker", UnitKind::Croaker),
    ("leapfrog", UnitKind::Leapfrog),
    ("shellwarden", UnitKind::Shellwarden),
    ("shell", UnitKind::Shellwarden),
    ("bogwhisper", UnitKind::Bogwhisper),
    ("bog", UnitKind::Bogwhisper),
    ("murk", UnitKind::MurkCommander),
    // LLAMA
    ("bandit", UnitKind::Bandit),
    ("titan", UnitKind::HeapTitan),
    ("glitch", UnitKind::GlitchRat),
    ("patch", UnitKind::PatchPossum),
    ("grease", UnitKind::GreaseMonkey),
    ("drop", UnitKind::DeadDropUnit),
    ("wrecker", UnitKind::Wrecker),
    ("diver", UnitKind::DumpsterDiver),
    ("junkyard", UnitKind::JunkyardKing),
];

/// Units that share a spoken name across factions.
const SHARED_UNIT_NAMES: &[(UnitKind, UnitKind)] = &[
    (UnitKind::MurderScrounger, UnitKind::Scrounger),
    (UnitKind::SeekerTunneler, UnitKind::Tunneler),
];

/// True if a unit of `kind` answers to the spoken name parsed as `spoken`.
pub fn unit_name_matches(spoken: UnitKind, kind: UnitKind) -> bool {
    spoken == kind
        || SHARED_UNIT_NAMES
            .iter()
            .any(|&(a, b)| (spoken == a && kind == b) || (spoken == b && kind == a))
}

/// The spoken name of one unit of `kind`: "hisser", "fox".
pub fn unit_word(kind: UnitKind) -> &'static str {
    UNIT_NAMES
        .iter()
        .find(|(_, k)| unit_name_matches(*k, kind))
        .map_or("unit", |(word, _)| *word)
}

/// HUD label for a group of units of `kind`: "Hissers", "Foxes".
pub fn unit_group_label(kind: UnitKind) -> String {
    let name = unit_word(kind);
    let mut label = capitalize(name);
    // "mech" ends in a hard ch: "Mechs", not "Meches".
    if name != "mech"
        && (name.ends_with('x')
            || name.ends_with('s')
            || name.ends_with("sh")
            || name.ends_with("ch"))
    {
        label.push_str("es");
    } else {
        label.push('s');
    }
    label
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Classify one exact keyword into its role. [`parse_voice_text`] adds
/// stemming and fuzzy unit names on top.
pub fn classify_keyword(keyword: &str) -> KeywordRole {
    if let Some((_, kind)) = UNIT_NAMES.iter().find(|(word, _)| *word == keyword) {
        return KeywordRole::UnitName(*kind);
    }
    match keyword {
        // Agent commands
        "attack" => KeywordRole::Agent(AgentAction::Attack),
        "retreat" => KeywordRole::Agent(AgentAction::Retreat),
        "move" => KeywordRole::Agent(AgentAction::Move),
        "defend" => KeywordRole::Agent(AgentAction::Defend),
        "hold" => KeywordRole::Agent(AgentAction::Hold),
        "patrol" => KeywordRole::Agent(AgentAction::Patrol),
        "gather" => KeywordRole::Agent(AgentAction::Gather),
        "scout" => KeywordRole::Agent(AgentAction::Scout),
        "build" => KeywordRole::Agent(AgentAction::Build),
        "train" => KeywordRole::Agent(AgentAction::Train),
        "stop" => KeywordRole::Agent(AgentAction::Stop),
        "follow" => KeywordRole::Agent(AgentAction::Follow),
        "guard" => KeywordRole::Agent(AgentAction::Guard),
        "heal" => KeywordRole::Agent(AgentAction::Heal),
        "flank" => KeywordRole::Agent(AgentAction::Flank),
        "charge" => KeywordRole::Agent(AgentAction::Charge),
        "siege" => KeywordRole::Agent(AgentAction::Siege),
        "rally" => KeywordRole::Agent(AgentAction::Rally),
        "use" => KeywordRole::Agent(AgentAction::UseAbility),
        "select" => KeywordRole::Agent(AgentAction::Select),
        "deselect" => KeywordRole::Agent(AgentAction::Deselect),
        "set" => KeywordRole::Agent(AgentAction::SetGroup),
        "abort" => KeywordRole::Agent(AgentAction::Cancel),
        "research" => KeywordRole::Agent(AgentAction::Research),
        "upgrade" => KeywordRole::Agent(AgentAction::Research),

        // Self-cast ability keywords (range=ZERO only)
        "zoomies" | "zoom" => KeywordRole::Ability(AbilityId::Zoomies),
        "loaf" => KeywordRole::Ability(AbilityId::LoafMode),
        "spite" => KeywordRole::Ability(AbilityId::SpiteCarry),
        "nap" | "powernap" => KeywordRole::Ability(AbilityId::SiegeNap),
        "shadow" => KeywordRole::Ability(AbilityId::ShadowNetwork),
        "booby" => KeywordRole::Ability(AbilityId::BoobyTrap),
        "tunnel" => KeywordRole::Ability(AbilityId::TunnelNetwork),
        "uplink" => KeywordRole::Ability(AbilityId::LeChatUplink),

        // Upgrade category keywords
        "damage" | "claws" | "fangs" | "talons" | "teeth" => {
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        }
        "health" | "armor" | "fur" | "hide" | "plumage" => {
            KeywordRole::Upgrade(UpgradeCategory::Health)
        }
        "speed" | "paws" | "wings" | "mucus" => KeywordRole::Upgrade(UpgradeCategory::Speed),

        // Selectors
        // "everyone" is "all" with nobody left to name; see SELECTORS_WANTING_A_NAME.
        "all" | "screen" | "everyone" => KeywordRole::Selector(SelectorKind::All),
        "selected" => KeywordRole::Selector(SelectorKind::Selected),
        "group" => KeywordRole::Selector(SelectorKind::Group),
        "army" => KeywordRole::Selector(SelectorKind::Army),
        "workers" | "worker" => KeywordRole::Selector(SelectorKind::Workers),
        "idle" => KeywordRole::Selector(SelectorKind::Idle),
        "nearby" => KeywordRole::Selector(SelectorKind::Nearby),

        // Control group numbers (the tokenizer turns "one" into "1")
        "1" | "one" => KeywordRole::GroupNumber(1),
        "2" | "two" => KeywordRole::GroupNumber(2),
        "3" | "three" => KeywordRole::GroupNumber(3),
        "4" | "four" => KeywordRole::GroupNumber(4),
        "5" | "five" => KeywordRole::GroupNumber(5),
        "6" | "six" => KeywordRole::GroupNumber(6),
        "7" | "seven" => KeywordRole::GroupNumber(7),
        "8" | "eight" => KeywordRole::GroupNumber(8),
        "9" | "nine" => KeywordRole::GroupNumber(9),

        // Conjunctions
        "and" => KeywordRole::Conjunction(ConjunctionKind::And),
        "with" => KeywordRole::Conjunction(ConjunctionKind::With),
        "except" | "but" => KeywordRole::Conjunction(ConjunctionKind::Except),
        "not" => KeywordRole::Conjunction(ConjunctionKind::Not),

        // Directions
        "north" => KeywordRole::Direction(DirectionKind::North),
        "south" => KeywordRole::Direction(DirectionKind::South),
        "east" => KeywordRole::Direction(DirectionKind::East),
        "west" => KeywordRole::Direction(DirectionKind::West),

        // Buildings — generic role names (faction-agnostic)
        "barracks" | "training" => KeywordRole::Building(BuildingKind::Barracks),
        "refinery" | "depot" | "resource" | "economy" => {
            KeywordRole::Building(BuildingKind::Refinery)
        }
        "tech" | "technology" => KeywordRole::Building(BuildingKind::Rack),
        "lab" => KeywordRole::Building(BuildingKind::Post),
        "tower" | "defense" | "turret" => KeywordRole::Building(BuildingKind::Tower),
        "supply" | "population" | "housing" => KeywordRole::Building(BuildingKind::Supply),
        "garrison" | "gate" | "bunker" => KeywordRole::Building(BuildingKind::Garrison),
        "box" | "headquarters" | "hq" => KeywordRole::Building(BuildingKind::Box),

        // Buildings — CatGpt faction names
        "tree" => KeywordRole::Building(BuildingKind::Barracks), // CatTree
        "market" | "fish" => KeywordRole::Building(BuildingKind::Refinery), // FishMarket
        "rack" | "server" => KeywordRole::Building(BuildingKind::Rack), // ServerRack
        "post" | "scratching" => KeywordRole::Building(BuildingKind::Post), // ScratchingPost
        "litter" => KeywordRole::Building(BuildingKind::Supply), // LitterBox
        "laser" | "pointer" => KeywordRole::Building(BuildingKind::Tower), // LaserPointer
        "flap" => KeywordRole::Building(BuildingKind::Garrison), // CatFlap

        // Buildings — TheClawed faction names
        "nesting" => KeywordRole::Building(BuildingKind::Barracks), // NestingBox
        "vault" | "seed" => KeywordRole::Building(BuildingKind::Refinery), // SeedVault
        "junk" | "transmitter" => KeywordRole::Building(BuildingKind::Rack), // JunkTransmitter / JunkServer
        "gnaw" => KeywordRole::Building(BuildingKind::Post),                 // GnawLab
        "warren" => KeywordRole::Building(BuildingKind::Supply),             // WarrenExpansion
        "squeak" => KeywordRole::Building(BuildingKind::Tower),              // SqueakTower
        "mousehole" | "mouse" => KeywordRole::Building(BuildingKind::Garrison), // Mousehole

        // Buildings — SeekersOfTheDeep faction names
        "hollow" => KeywordRole::Building(BuildingKind::Barracks), // WarHollow
        "burrow" => KeywordRole::Building(BuildingKind::Refinery), // BurrowDepot
        "tap" | "core" => KeywordRole::Building(BuildingKind::Rack), // CoreTap
        "claw" | "marks" => KeywordRole::Building(BuildingKind::Post), // ClawMarks
        "deep" => KeywordRole::Building(BuildingKind::Supply),     // DeepWarren
        "slag" => KeywordRole::Building(BuildingKind::Tower),      // SlagThrower
        "bulwark" => KeywordRole::Building(BuildingKind::Garrison), // BulwarkGate

        // Buildings — TheMurder faction names
        "rookery" => KeywordRole::Building(BuildingKind::Barracks), // Rookery
        "carrion" | "cache" => KeywordRole::Building(BuildingKind::Refinery), // CarrionCache
        "antenna" | "array" => KeywordRole::Building(BuildingKind::Rack), // AntennaArray
        "panopticon" => KeywordRole::Building(BuildingKind::Post),  // Panopticon
        "nest" => KeywordRole::Building(BuildingKind::Supply),      // NestBox
        "watchtower" | "watch" => KeywordRole::Building(BuildingKind::Tower), // Watchtower
        "thorn" | "hedge" => KeywordRole::Building(BuildingKind::Garrison), // ThornHedge

        // Buildings — LLAMA faction names
        "chop" | "shop" => KeywordRole::Building(BuildingKind::Barracks), // ChopShop
        "scrap" | "heap" => KeywordRole::Building(BuildingKind::Refinery), // ScrapHeap
        // "junk" already mapped above (shared with TheClawed — both → Rack)
        "tinker" | "bench" => KeywordRole::Building(BuildingKind::Post), // TinkerBench
        "trash" | "pile" => KeywordRole::Building(BuildingKind::Supply), // TrashPile
        "tetanus" => KeywordRole::Building(BuildingKind::Tower),         // TetanusTower
        "relay" | "dumpster" => KeywordRole::Building(BuildingKind::Garrison), // DumpsterRelay

        // Buildings — Croak faction names
        "spawning" | "pools" | "pool" => KeywordRole::Building(BuildingKind::Barracks), // SpawningPools
        "lily" => KeywordRole::Building(BuildingKind::Refinery), // LilyMarket
        "sunken" => KeywordRole::Building(BuildingKind::Rack),   // SunkenServer
        "fossil" | "stones" => KeywordRole::Building(BuildingKind::Post), // FossilStones
        "reed" | "bed" => KeywordRole::Building(BuildingKind::Supply), // ReedBed
        "spore" => KeywordRole::Building(BuildingKind::Tower),   // SporeTower
        "tidal" => KeywordRole::Building(BuildingKind::Garrison), // TidalGate

        // Meta
        "base" => KeywordRole::Meta(MetaAction::Base),
        "cancel" => KeywordRole::Meta(MetaAction::Cancel),
        "help" => KeywordRole::Meta(MetaAction::Help),
        "undo" => KeywordRole::Meta(MetaAction::Undo),
        "yes" => KeywordRole::Meta(MetaAction::Yes),
        "no" => KeywordRole::Meta(MetaAction::No),

        // Special / unknown
        "unknown" | "silence" => KeywordRole::Ignored,

        _ => KeywordRole::Unrecognized,
    }
}

// ---------------------------------------------------------------------------
// Full-text voice command parsing
// ---------------------------------------------------------------------------

/// Multi-word phrases and synonyms, rewritten before keyword classification.
const RTS_PHRASES: &[(&[&str], &[&str])] = &[
    (&["fall", "back"], &["retreat"]),
    (&["full", "back"], &["retreat"]),
    (&["fallback"], &["retreat"]),
    (&["fullback"], &["retreat"]),
    (&["pull", "back"], &["retreat"]),
    (&["pullback"], &["retreat"]),
    (&["back", "off"], &["retreat"]),
    (&["get", "back"], &["retreat"]),
    (&["go", "back"], &["retreat"]),
    (&["come", "back"], &["retreat"]),
    (&["run", "away"], &["retreat"]),
    (&["withdraw"], &["retreat"]),
    (&["hold", "position"], &["hold"]),
    (&["hold", "the", "line"], &["hold"]),
    (&["hold", "your", "ground"], &["hold"]),
    (&["stand", "your", "ground"], &["hold"]),
    (&["stand", "ground"], &["hold"]),
    (&["halt"], &["stop"]),
    (&["freeze"], &["stop"]),
    (&["everybody"], &["everyone"]),
    (&["all", "units"], &["everyone"]),
    (&["all", "of", "them"], &["everyone"]),
    (&["all", "of", "you"], &["everyone"]),
    // Full names of units players call by one word.
    (&["flying", "fox"], &["fox"]),
    (&["flying", "foxes"], &["foxes"]),
    (&["mech", "commander"], &["mech"]),
    (&["mech", "commanders"], &["mechs"]),
    (&["ferret", "sapper"], &["sapper"]),
    (&["ferret", "sappers"], &["sappers"]),
    (&["go"], &["move"]),
    (&["head"], &["move"]),
    (&["engage"], &["attack"]),
    (&["open", "fire"], &["attack"]),
    (&["fire"], &["attack"]),
    (&["control", "group"], &["group"]),
    (&["come", "on"], &[]),
    (&["all", "right"], &["alright"]),
    // Orders said with two verbs; any other second verb stops the command.
    (&["hold", "fire"], &["hold"]),
    (&["hold", "your", "fire"], &["hold"]),
    (&["cease", "fire"], &["stop"]),
    (&["stop", "moving"], &["stop"]),
    (&["stop", "attacking"], &["stop"]),
    (&["attack", "move"], &["attack"]),
    // Whisper writes the name for the verb: "mousers, Scott west".
    (&["scott"], &["scout"]),
];

/// Words that may open a command without naming anyone ("hey", "okay",
/// "uh", "please"). Each one is a word Whisper could write for a misheard
/// name, so the list holds only openers that sound like no unit name. Not
/// "now" or "let's": Whisper turns the "-lers" of yowlers and pawdlers into
/// "let's" and their first syllable into "now" ("Now let's move east.").
const LEAD_IN_WORDS: &[&str] = &[
    "hey", "okay", "ok", "alright", "please", "uh", "um", "uhh", "umm", "oh", "quick", "quickly",
];

/// "Nuisance is fall back.": Whisper splits a plural name into the name and
/// "is". Allowed only right after a name; "This is attack." stops.
const COPULAS: &[&str] = &["is", "are", "was", "were"];

/// Words that address all of the player's units ("guys", "troops").
const GROUP_NOUNS: &[&str] = &[
    "guys", "units", "unit", "troops", "team", "squad", "cats", "kitties",
];

/// Words that point at units named right after them ("the hissers", "you
/// guys", "those chonks"). In front of the verb with no name after them,
/// the name was misheard: "yowlers attack" comes back as "your attack".
const DETERMINERS: &[&str] = &[
    "a", "an", "the", "my", "our", "your", "you", "this", "that", "these", "those", "every",
];

/// Selector words that, after the verb, are usually followed by a unit name
/// ("attack with all chonks", "select all hissers", "idle mousers"). An
/// unknown word right after one is that name misheard, so the order stops
/// instead of reaching every unit. "everyone" and "all units" name nobody
/// further and never wait.
const SELECTORS_WANTING_A_NAME: &[&str] = &["all", "screen", "idle", "nearby", "selected"];

/// The scout of each faction that has one, for "train a scout" ("scout" is
/// also a verb).
const SCOUT_UNITS: &[UnitKind] = &[
    UnitKind::Mouser,
    UnitKind::Sentinel,
    UnitKind::Dustclaw,
    UnitKind::DeadDropUnit,
];

/// Words Whisper writes for a spoken control-group number right after "group".
const GROUP_NUMBER_HOMOPHONES: &[(&str, u8)] = &[
    ("won", 1),
    ("to", 2),
    ("too", 2),
    ("tree", 3),
    ("free", 3),
    ("for", 4),
    ("fore", 4),
];

/// Commands to suggest when the words made no command: "didn't catch that.
/// Try "fall back"". The bench's command set, with every order and direction.
pub const RTS_EXAMPLES: &[&str] = &[
    "all attack",
    "hissers attack",
    "chonks hold the line",
    "retreat",
    "fall back",
    "pull back",
    "stop",
    "hold position",
    "move north",
    "move south",
    "move east",
    "move west",
    "workers gather",
    "build a cat tree",
    "train a hisser",
    "zoomies",
    "group one",
    "set group two",
    "research damage",
    "charge",
    "catnappers siege",
    "mousers scout west",
    "select all hissers",
    "army attack",
];

/// The catGPT roster: the units [`parse_voice_text`] guesses misheard names for.
pub const CATGPT_ROSTER: &[UnitKind] = &[
    UnitKind::Pawdler,
    UnitKind::Nuisance,
    UnitKind::Chonk,
    UnitKind::FlyingFox,
    UnitKind::Hisser,
    UnitKind::Yowler,
    UnitKind::Mouser,
    UnitKind::Catnapper,
    UnitKind::FerretSapper,
    UnitKind::MechCommander,
];

/// Parsed result of a full voice transcription.
#[derive(Debug, Clone, Default)]
pub struct ParsedVoiceCommand {
    pub action: Option<AgentAction>,
    pub selector: Option<SelectorKind>,
    pub unit_filter: Option<UnitKind>,
    pub direction: Option<DirectionKind>,
    pub building: Option<BuildingKind>,
    pub ability: Option<AbilityId>,
    pub upgrade: Option<UpgradeCategory>,
    pub group_number: Option<u8>,
    /// First word before the verb that names nobody, or a verb followed by
    /// a different verb: a unit name we failed to hear. See
    /// [`parse_voice_command`].
    pub unknown_subject: Option<String>,
    /// First unknown word after the verb, including a number that follows
    /// no "group".
    pub unknown_object: Option<String>,
}

impl ParsedVoiceCommand {
    /// The word that stops this command, if any. An unknown word in front of
    /// the verb is a unit name we failed to hear; an unknown word after it
    /// matters when nothing else names the units. Guessing "all units" in
    /// either case would send the wrong army.
    ///
    /// Commands that never use the unit selection (gather, build, research)
    /// cannot widen, so stray words do not stop them; "train" still needs
    /// its object, or a misheard unit would train a worker.
    pub fn unheard_word(&self) -> Option<&str> {
        let selection_matters = self.action.is_none_or(uses_unit_selection);
        if selection_matters && let Some(word) = &self.unknown_subject {
            return Some(word);
        }
        let object_matters = selection_matters || self.action == Some(AgentAction::Train);
        if object_matters && self.unit_filter.is_none() && self.selector.is_none() {
            return self.unknown_object.as_deref();
        }
        None
    }

    /// True for "group 2" with no verb: recall that control group.
    pub fn is_group_recall(&self) -> bool {
        self.action.is_none()
            && self.selector == Some(SelectorKind::Group)
            && self.group_number.is_some()
    }

    /// True when "group N" picks the units ("group one attack"), not when it
    /// is the group being assigned ("set group one").
    pub fn selects_control_group(&self) -> bool {
        self.selector == Some(SelectorKind::Group) && self.action != Some(AgentAction::SetGroup)
    }

    /// Who the command addresses, for the HUD: "Hissers", "All units", "Army".
    pub fn scope_label(&self) -> String {
        let units = |all: &str| self.unit_filter.map_or(all.to_string(), unit_group_label);
        if self.selects_control_group() {
            let group = self
                .group_number
                .map_or("Group".into(), |n| format!("Group {n}"));
            return match self.unit_filter {
                Some(kind) => format!("{group} {}", unit_group_label(kind).to_lowercase()),
                None => group,
            };
        }
        match self.selector {
            Some(SelectorKind::Selected) => "Selected".into(),
            Some(SelectorKind::Workers) => "Workers".into(),
            Some(SelectorKind::Army) => "Army".into(),
            Some(SelectorKind::Nearby) => format!("Nearby {}", units("units").to_lowercase()),
            Some(SelectorKind::Idle) => format!("Idle {}", units("units").to_lowercase()),
            _ => units("All units"),
        }
    }

    /// What the words became, as the HUD shows it: "Hissers: attack",
    /// "Build barracks". `None` when the words make no command.
    pub fn describe(&self) -> Option<String> {
        if self.unheard_word().is_some() {
            return None;
        }
        if self.is_group_recall() {
            return Some(format!("Select group {}", self.group_number?));
        }
        let scope = self.scope_label();
        let dir = self
            .direction
            .map_or(String::new(), |d| format!(" {}", direction_word(d)));
        Some(match self.action? {
            AgentAction::Attack | AgentAction::Siege => format!("{scope}: attack"),
            AgentAction::Charge => format!("{scope}: charge{dir}"),
            AgentAction::Retreat => format!("{scope}: retreat"),
            AgentAction::Move => format!("{scope}: move{dir}"),
            AgentAction::Patrol => format!("{scope}: patrol{dir}"),
            AgentAction::Scout => format!("{scope}: scout{dir}"),
            AgentAction::Flank => format!("{scope}: flank{dir}"),
            AgentAction::Hold | AgentAction::Defend | AgentAction::Guard => {
                format!("{scope}: hold")
            }
            AgentAction::Stop => format!("{scope}: stop"),
            AgentAction::Rally => format!("Rally point{dir}"),
            AgentAction::Build => format!("Build {}", building_word(self.building?)),
            AgentAction::Train => {
                format!("Train {}", self.unit_filter.map_or("worker", unit_word))
            }
            AgentAction::UseAbility => format!("{scope}: {}", ability_words(self.ability?)),
            AgentAction::Gather => "Workers: gather".into(),
            AgentAction::Cancel => "Cancel production".into(),
            AgentAction::Research => format!("Research {}", upgrade_word(self.upgrade?)),
            AgentAction::Select => format!("Select {}", scope.to_lowercase()),
            AgentAction::Deselect => "Deselect".into(),
            AgentAction::SetGroup => format!("{scope} -> group {}", self.group_number?),
            AgentAction::Follow | AgentAction::Heal => return None,
        })
    }
}

/// "LoafMode" -> "loaf mode".
fn ability_words(id: AbilityId) -> String {
    let mut out = String::new();
    for c in format!("{id:?}").chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// True for commands that act on the units the player named.
fn uses_unit_selection(action: AgentAction) -> bool {
    !matches!(
        action,
        AgentAction::Gather
            | AgentAction::Build
            | AgentAction::Train
            | AgentAction::Research
            | AgentAction::Cancel
            | AgentAction::Rally
            | AgentAction::Deselect
    )
}

fn direction_word(dir: DirectionKind) -> &'static str {
    match dir {
        DirectionKind::North => "north",
        DirectionKind::South => "south",
        DirectionKind::East => "east",
        DirectionKind::West => "west",
    }
}

fn building_word(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Barracks | BuildingKind::Tree => "barracks",
        BuildingKind::Refinery | BuildingKind::Market => "resource depot",
        BuildingKind::Tower => "defense tower",
        BuildingKind::Box => "HQ",
        BuildingKind::Rack => "tech building",
        BuildingKind::Post => "research building",
        BuildingKind::Supply => "supply building",
        BuildingKind::Garrison => "garrison",
    }
}

fn upgrade_word(cat: UpgradeCategory) -> &'static str {
    match cat {
        UpgradeCategory::Damage => "damage",
        UpgradeCategory::Health => "health",
        UpgradeCategory::Speed => "speed",
    }
}

/// Classify one token: exact keyword, then its stems, then a fuzzy match
/// against the unit names in `fuzzy_names`.
fn classify_token(token: &str, fuzzy_names: &[(&str, UnitKind)]) -> KeywordRole {
    for stem in stem_candidates(token) {
        let role = classify_keyword(&stem);
        if role != KeywordRole::Unrecognized {
            return role;
        }
    }
    closest_word(token, fuzzy_names).map_or(KeywordRole::Unrecognized, KeywordRole::UnitName)
}

/// Parse a transcription for a catGPT player. See [`parse_voice_command`].
pub fn parse_voice_text(text: &str) -> ParsedVoiceCommand {
    parse_voice_command(text, CATGPT_ROSTER)
}

/// Parse a full transcription into a structured voice command.
///
/// Tokenizes (see [`crate::normalize::tokenize`]), rewrites synonyms such as
/// "fall back" -> "retreat", then classifies each word through its stems
/// ("hissers" -> "hisser"). Unknown words get a fuzzy match against the unit
/// names in `roster` ("hisers" -> hisser), alone or joined with the next word
/// ("cat napper" -> catnapper). Keeps the first word of each role.
///
/// Every word in front of the verb must name units or be a lead-in; see
/// [`subject_word`]. Anything else is a unit name Whisper got wrong
/// ("hissers attack" heard as "This is attack.", "yowlers retreat" as
/// "North, retreat."), recorded in `unknown_subject` so the command stops
/// instead of reaching every unit. A second, different verb means the first
/// one was a misheard name ("pawdlers gather" heard as "Hold. Let's
/// gather."): the first verb becomes `unknown_subject` and the second is the
/// command. A number that follows no "group" is never a group ("Two
/// attack.", "Go one.").
pub fn parse_voice_command(text: &str, roster: &[UnitKind]) -> ParsedVoiceCommand {
    let tokens = apply_phrases(&tokenize(text), RTS_PHRASES);
    let fuzzy_names: Vec<(&str, UnitKind)> = UNIT_NAMES
        .iter()
        .filter(|(_, kind)| roster.iter().any(|r| unit_name_matches(*r, *kind)))
        .copied()
        .collect();

    let mut result = ParsedVoiceCommand::default();
    let mut verb_word: Option<&str> = None;
    // A determiner in front of the verb still waiting for the name it points at.
    let mut dangling_determiner: Option<&str> = None;
    let mut named = false;
    let mut previous = Subject::Passes;
    // After the verb: "all", "idle"... still waiting for the name after it.
    let mut selector_wants_name = false;
    // A verb inside the object of build / research ("build a guard tower",
    // "research attack speed"), used when nothing else names the object.
    let mut object_hint: Option<AgentAction> = None;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i].as_str();
        let after_group = i > 0 && tokens[i - 1] == "group";
        let homophone = after_group
            .then(|| GROUP_NUMBER_HOMOPHONES.iter().find(|(w, _)| *w == token))
            .flatten();
        let (role, width) = match homophone {
            Some((_, n)) => (KeywordRole::GroupNumber(*n), 1),
            None => {
                let role = classify_token(token, &fuzzy_names);
                let joined = (role == KeywordRole::Unrecognized)
                    .then(|| tokens.get(i + 1))
                    .flatten()
                    .map(|next| classify_token(&format!("{token}{next}"), &fuzzy_names));
                match joined {
                    Some(KeywordRole::UnitName(kind)) => (KeywordRole::UnitName(kind), 2),
                    _ => (role, 1),
                }
            }
        };
        i += width;

        let verb = match role {
            KeywordRole::Agent(action) => Some(action),
            KeywordRole::Ability(_) => Some(AgentAction::UseAbility),
            _ => None,
        };
        if let Some(action) = verb {
            match (result.action, verb_word) {
                // "research attack damage", "build a guard tower", "train a
                // scout": the second verb is part of the object.
                (Some(first), Some(_)) if takes_object(first) => {
                    if first == AgentAction::Train && action == AgentAction::Scout {
                        // No scout on this roster: train nothing, not a worker.
                        match roster.iter().find(|k| SCOUT_UNITS.contains(k)) {
                            Some(kind) => {
                                result.unit_filter.get_or_insert(*kind);
                            }
                            None => {
                                result
                                    .unknown_object
                                    .get_or_insert_with(|| token.to_string());
                            }
                        }
                    }
                    object_hint.get_or_insert(action);
                }
                (Some(first), Some(first_word)) if first != action => {
                    result
                        .unknown_subject
                        .get_or_insert_with(|| first_word.to_string());
                    result.action = Some(action);
                    verb_word = Some(token);
                }
                (Some(_), _) => {}
                (None, _) => {
                    result.action = Some(action);
                    verb_word = Some(token);
                    if let Some(word) = dangling_determiner.take() {
                        result
                            .unknown_subject
                            .get_or_insert_with(|| word.to_string());
                    }
                }
            }
        }

        match role {
            KeywordRole::UnitName(kind) => {
                result.unit_filter.get_or_insert(kind);
            }
            KeywordRole::Selector(sel) => {
                result.selector.get_or_insert(sel);
            }
            KeywordRole::Direction(dir) => {
                result.direction.get_or_insert(dir);
            }
            KeywordRole::Building(bk) => {
                result.building.get_or_insert(bk);
            }
            KeywordRole::Ability(id) => {
                result.ability.get_or_insert(id);
            }
            KeywordRole::Upgrade(cat) => {
                result.upgrade.get_or_insert(cat);
            }
            KeywordRole::GroupNumber(n) if after_group => {
                result.group_number.get_or_insert(n);
            }
            // "cancel" throws away everything said before it.
            KeywordRole::Meta(MetaAction::Cancel) => {
                result = ParsedVoiceCommand::default();
                verb_word = None;
                dangling_determiner = None;
                named = false;
                previous = Subject::Passes;
                continue;
            }
            _ => {}
        }

        if verb.is_some() {
            selector_wants_name = false;
            continue;
        }
        if result.action.is_none() {
            let subject = subject_word(&role, token, after_group, previous, named);
            match subject {
                Subject::Names => {
                    named = true;
                    dangling_determiner = None;
                }
                Subject::Points => {
                    dangling_determiner.get_or_insert(token);
                }
                Subject::Passes => {}
                Subject::Stops => {
                    result
                        .unknown_subject
                        .get_or_insert_with(|| token.to_string());
                }
            }
            previous = subject;
        } else {
            let stray = match role {
                KeywordRole::Unrecognized => !is_filler(token),
                KeywordRole::GroupNumber(_) => !after_group,
                _ => false,
            };
            if stray {
                result
                    .unknown_object
                    .get_or_insert_with(|| token.to_string());
            }
            // "attack with all <misheard name>": the name is missing, so the
            // command must not fall back to "all".
            if selector_wants_name && stray && !GROUP_NOUNS.contains(&token) {
                result
                    .unknown_subject
                    .get_or_insert_with(|| token.to_string());
            }
            // "attack with everyone except the hissers" has no exclusion to
            // give; without this it commanded only the hissers.
            if role == KeywordRole::Conjunction(ConjunctionKind::Except) {
                result
                    .unknown_subject
                    .get_or_insert_with(|| token.to_string());
            }
            let waits = matches!(role, KeywordRole::Unrecognized)
                && (is_filler(token) || DETERMINERS.contains(&token));
            selector_wants_name = if matches!(role, KeywordRole::Selector(_)) {
                SELECTORS_WANTING_A_NAME.contains(&token)
            } else {
                selector_wants_name && waits
            };
        }
    }

    if result.upgrade.is_none()
        && result.action == Some(AgentAction::Research)
        && let Some(AgentAction::Attack | AgentAction::Charge | AgentAction::Siege) = object_hint
    {
        result.upgrade = Some(UpgradeCategory::Damage);
    }
    if result.building.is_none()
        && result.action == Some(AgentAction::Build)
        && let Some(AgentAction::Guard | AgentAction::Defend) = object_hint
    {
        result.building = Some(BuildingKind::Tower);
    }
    result
}

/// Verbs whose object names a thing, not units: a verb after them is part of
/// that object ("build a guard tower"), not a second order.
fn takes_object(action: AgentAction) -> bool {
    matches!(
        action,
        AgentAction::Build | AgentAction::Train | AgentAction::Research
    )
}

/// What a word in front of the verb says about who the command is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// Names units: "hissers", "army", "group 2", "guys".
    Names,
    /// Points at a name that must follow: "the", "your", "you".
    Points,
    /// Names nobody but stops nothing: "hey", "please", "and" after a
    /// name, "is" right after a name.
    Passes,
    /// Names nobody: a unit name Whisper got wrong.
    Stops,
}

/// Judge one word in front of the verb. Only names, determiners with a name
/// after them, and a few lead-ins may come before the verb; a direction,
/// a number with no "group" before it, a building, a pronoun, "except" or
/// any unknown word stops the command.
fn subject_word(
    role: &KeywordRole,
    token: &str,
    after_group: bool,
    previous: Subject,
    named: bool,
) -> Subject {
    match role {
        KeywordRole::UnitName(_) | KeywordRole::Selector(_) => Subject::Names,
        KeywordRole::GroupNumber(_) if after_group => Subject::Names,
        KeywordRole::Conjunction(ConjunctionKind::And | ConjunctionKind::With) if named => {
            Subject::Passes
        }
        // "no no no, fall back!"
        KeywordRole::Meta(MetaAction::No) => Subject::Passes,
        KeywordRole::Unrecognized if GROUP_NOUNS.contains(&token) => Subject::Names,
        KeywordRole::Unrecognized if DETERMINERS.contains(&token) => Subject::Points,
        KeywordRole::Unrecognized if LEAD_IN_WORDS.contains(&token) => Subject::Passes,
        KeywordRole::Unrecognized if COPULAS.contains(&token) && previous == Subject::Names => {
            Subject::Passes
        }
        _ => Subject::Stops,
    }
}

// ---------------------------------------------------------------------------
// What an order needs from the armies' tables
// ---------------------------------------------------------------------------

/// Infer the player's faction from their HQ building kind.
pub(crate) fn infer_faction_from_hq(hq_kind: cc_core::components::BuildingKind) -> Faction {
    match hq_kind {
        cc_core::components::BuildingKind::TheBox => Faction::CatGpt,
        cc_core::components::BuildingKind::TheBurrow => Faction::TheClawed,
        cc_core::components::BuildingKind::TheSett => Faction::SeekersOfTheDeep,
        cc_core::components::BuildingKind::TheParliament => Faction::TheMurder,
        cc_core::components::BuildingKind::TheDumpster => Faction::Llama,
        cc_core::components::BuildingKind::TheGrotto => Faction::Croak,
        _ => Faction::CatGpt, // fallback
    }
}

/// Resolve an UpgradeCategory to a faction-specific UpgradeType by matching variant names.
///
/// Returns None if the faction has no research upgrade in the given category
/// (e.g. CatGpt has SiegeTraining in slot [2], not a speed upgrade).
pub fn resolve_upgrade(faction: Faction, category: UpgradeCategory) -> Option<UpgradeType> {
    let fmap = faction_map(faction);
    let is_match = |u: &UpgradeType| match category {
        UpgradeCategory::Damage => matches!(
            u,
            UpgradeType::SharperClaws
                | UpgradeType::SharperTeeth
                | UpgradeType::SharperFangs
                | UpgradeType::SharperTalons
                | UpgradeType::RustyFangs
        ),
        UpgradeCategory::Health => matches!(
            u,
            UpgradeType::ThickerFur
                | UpgradeType::ThickerHide
                | UpgradeType::ReinforcedHide
                | UpgradeType::HardenedPlumage
                | UpgradeType::ScrapPlating
                | UpgradeType::TougherHide
        ),
        UpgradeCategory::Speed => matches!(
            u,
            UpgradeType::NimblePaws
                | UpgradeType::QuickPaws
                | UpgradeType::SwiftWings
                | UpgradeType::SlickerMucus
                | UpgradeType::TrashRunning
        ),
    };
    fmap.research_upgrades.iter().find(|u| is_match(u)).copied()
}

/// How long the golden voice-command speed buff lasts: 15 s at 10 Hz.
/// Another combat command refreshes it; it never stacks.
pub const VOICE_BUFF_DURATION: u32 = 150;

/// Apply the golden voice-command SpeedBuff to a set of entities, refreshing
/// the one already there instead of adding another.
pub fn apply_voice_buff_to_entities(
    commands: &mut Commands,
    entities: &[Entity],
    status_query: &Query<Option<&StatusEffects>, Without<Dead>>,
) {
    for &entity in entities {
        commands.entity(entity).insert(VoiceBuffed);

        let has_status = status_query.get(entity).ok().flatten().is_some();

        if has_status {
            commands
                .entity(entity)
                .queue(move |mut entity_world: EntityWorldMut| {
                    if let Some(mut se) = entity_world.get_mut::<StatusEffects>() {
                        se.refresh_or_insert(
                            StatusEffectId::SpeedBuff,
                            VOICE_BUFF_DURATION,
                            EntityId(0),
                        );
                    }
                    if entity_world.get::<StatModifiers>().is_none() {
                        entity_world.insert(StatModifiers::default());
                    }
                });
        } else {
            let mut effects = StatusEffects::default();
            effects.effects.push(StatusInstance {
                effect: StatusEffectId::SpeedBuff,
                remaining_ticks: VOICE_BUFF_DURATION,
                stacks: 1,
                source: EntityId(0),
            });
            commands
                .entity(entity)
                .insert((effects, StatModifiers::default()));
        }
    }
}

/// Drop the golden tint once the voice speed buff has run out.
pub fn expire_voice_buff_marker(
    mut commands: Commands,
    buffed: Query<(Entity, Option<&StatusEffects>), With<VoiceBuffed>>,
) {
    for (entity, effects) in &buffed {
        if !effects.is_some_and(|e| e.has(StatusEffectId::SpeedBuff)) {
            commands.entity(entity).remove::<VoiceBuffed>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Keyword classification tests

    #[test]
    fn test_classify_agent_commands() {
        assert_eq!(
            classify_keyword("attack"),
            KeywordRole::Agent(AgentAction::Attack)
        );
        assert_eq!(
            classify_keyword("retreat"),
            KeywordRole::Agent(AgentAction::Retreat)
        );
        assert_eq!(
            classify_keyword("stop"),
            KeywordRole::Agent(AgentAction::Stop)
        );
        assert_eq!(
            classify_keyword("rally"),
            KeywordRole::Agent(AgentAction::Rally)
        );
    }

    #[test]
    fn test_classify_catgpt_units() {
        assert_eq!(
            classify_keyword("chonk"),
            KeywordRole::UnitName(UnitKind::Chonk)
        );
        assert_eq!(
            classify_keyword("fox"),
            KeywordRole::UnitName(UnitKind::FlyingFox)
        );
        assert_eq!(
            classify_keyword("sapper"),
            KeywordRole::UnitName(UnitKind::FerretSapper)
        );
        assert_eq!(
            classify_keyword("mech"),
            KeywordRole::UnitName(UnitKind::MechCommander)
        );
    }

    #[test]
    fn test_classify_abbreviations() {
        // Abbreviations map to same UnitKind as full name
        assert_eq!(
            classify_keyword("pawds"),
            KeywordRole::UnitName(UnitKind::Pawdler)
        );
        assert_eq!(
            classify_keyword("pawdler"),
            KeywordRole::UnitName(UnitKind::Pawdler)
        );
        assert_eq!(
            classify_keyword("napper"),
            KeywordRole::UnitName(UnitKind::Catnapper)
        );
        assert_eq!(
            classify_keyword("catnapper"),
            KeywordRole::UnitName(UnitKind::Catnapper)
        );
    }

    #[test]
    fn test_classify_other_faction_units_name_their_units() {
        // Every faction's units are in UnitKind now. These used to be
        // Ignored, which sent "nibblet attack" to every unit.
        assert_eq!(
            classify_keyword("nibblet"),
            KeywordRole::UnitName(UnitKind::Nibblet)
        );
        assert_eq!(
            classify_keyword("corvus"),
            KeywordRole::UnitName(UnitKind::CorvusRex)
        );
        assert_eq!(
            classify_keyword("gulper"),
            KeywordRole::UnitName(UnitKind::Gulper)
        );
        assert_eq!(
            classify_keyword("titan"),
            KeywordRole::UnitName(UnitKind::HeapTitan)
        );
    }

    #[test]
    fn test_classify_selectors() {
        assert_eq!(
            classify_keyword("all"),
            KeywordRole::Selector(SelectorKind::All)
        );
        assert_eq!(
            classify_keyword("screen"),
            KeywordRole::Selector(SelectorKind::All)
        );
        assert_eq!(
            classify_keyword("army"),
            KeywordRole::Selector(SelectorKind::Army)
        );
        assert_eq!(
            classify_keyword("workers"),
            KeywordRole::Selector(SelectorKind::Workers)
        );
    }

    #[test]
    fn test_classify_conjunctions() {
        assert_eq!(
            classify_keyword("and"),
            KeywordRole::Conjunction(ConjunctionKind::And)
        );
        assert_eq!(
            classify_keyword("except"),
            KeywordRole::Conjunction(ConjunctionKind::Except)
        );
    }

    #[test]
    fn test_classify_directions() {
        assert_eq!(
            classify_keyword("north"),
            KeywordRole::Direction(DirectionKind::North)
        );
        assert_eq!(
            classify_keyword("west"),
            KeywordRole::Direction(DirectionKind::West)
        );
    }

    #[test]
    fn test_classify_buildings() {
        assert_eq!(
            classify_keyword("tower"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("box"),
            KeywordRole::Building(BuildingKind::Box)
        );
    }

    #[test]
    fn test_classify_meta() {
        assert_eq!(
            classify_keyword("cancel"),
            KeywordRole::Meta(MetaAction::Cancel)
        );
        assert_eq!(classify_keyword("yes"), KeywordRole::Meta(MetaAction::Yes));
    }

    #[test]
    fn test_classify_group_numbers() {
        assert_eq!(classify_keyword("one"), KeywordRole::GroupNumber(1));
        assert_eq!(classify_keyword("three"), KeywordRole::GroupNumber(3));
    }

    #[test]
    fn test_classify_special_ignored() {
        assert_eq!(classify_keyword("unknown"), KeywordRole::Ignored);
        assert_eq!(classify_keyword("silence"), KeywordRole::Ignored);
    }

    #[test]
    fn test_classify_nearby() {
        assert_eq!(
            classify_keyword("nearby"),
            KeywordRole::Selector(SelectorKind::Nearby)
        );
    }

    #[test]
    fn test_infer_faction_from_hq() {
        use cc_core::components::BuildingKind as GBK;

        assert_eq!(infer_faction_from_hq(GBK::TheBox), Faction::CatGpt);
        assert_eq!(infer_faction_from_hq(GBK::TheBurrow), Faction::TheClawed);
        assert_eq!(
            infer_faction_from_hq(GBK::TheSett),
            Faction::SeekersOfTheDeep
        );
        assert_eq!(
            infer_faction_from_hq(GBK::TheParliament),
            Faction::TheMurder
        );
        assert_eq!(infer_faction_from_hq(GBK::TheDumpster), Faction::Llama);
        assert_eq!(infer_faction_from_hq(GBK::TheGrotto), Faction::Croak);
        // Non-HQ falls back to CatGpt
        assert_eq!(infer_faction_from_hq(GBK::CatTree), Faction::CatGpt);
    }

    #[test]
    fn test_apply_voice_buff_inserts_components() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();

        // Spawn two entities — one with existing StatusEffects, one without
        let e1 = world.spawn_empty().id();
        let e2 = world.spawn(StatusEffects::default()).id();
        let entities = vec![e1, e2];

        // Run the buff application via a one-shot system
        let entities_clone = entities.clone();
        let _ = world.run_system_once(
            move |mut commands: Commands,
                  status_q: Query<Option<&StatusEffects>, Without<Dead>>| {
                apply_voice_buff_to_entities(&mut commands, &entities_clone, &status_q);
            },
        );

        // Both should have VoiceBuffed marker
        assert!(
            world.get::<VoiceBuffed>(e1).is_some(),
            "e1 should have VoiceBuffed"
        );
        assert!(
            world.get::<VoiceBuffed>(e2).is_some(),
            "e2 should have VoiceBuffed"
        );

        // Both should have StatusEffects with SpeedBuff
        let se1 = world
            .get::<StatusEffects>(e1)
            .expect("e1 should have StatusEffects");
        assert_eq!(se1.effects.len(), 1);
        assert_eq!(se1.effects[0].effect, StatusEffectId::SpeedBuff);
        assert_eq!(se1.effects[0].remaining_ticks, VOICE_BUFF_DURATION);

        let se2 = world
            .get::<StatusEffects>(e2)
            .expect("e2 should have StatusEffects");
        assert_eq!(se2.effects.len(), 1);
        assert_eq!(se2.effects[0].effect, StatusEffectId::SpeedBuff);

        // Both should have StatModifiers
        assert!(
            world.get::<StatModifiers>(e1).is_some(),
            "e1 should have StatModifiers"
        );
        assert!(
            world.get::<StatModifiers>(e2).is_some(),
            "e2 should have StatModifiers"
        );
    }

    // parse_voice_text tests

    #[test]
    fn test_parse_simple_command() {
        let parsed = parse_voice_text("attack");
        assert_eq!(parsed.action, Some(AgentAction::Attack));
        assert_eq!(parsed.selector, None);
        assert_eq!(parsed.unit_filter, None);
        assert_eq!(parsed.direction, None);
    }

    #[test]
    fn test_parse_selector_and_command() {
        let parsed = parse_voice_text("all attack");
        assert_eq!(parsed.action, Some(AgentAction::Attack));
        assert_eq!(parsed.selector, Some(SelectorKind::All));
    }

    #[test]
    fn test_parse_unit_filter_and_command() {
        let parsed = parse_voice_text("hisser stop");
        assert_eq!(parsed.action, Some(AgentAction::Stop));
        assert_eq!(parsed.unit_filter, Some(UnitKind::Hisser));
    }

    #[test]
    fn test_parse_direction_command() {
        let parsed = parse_voice_text("move north");
        assert_eq!(parsed.action, Some(AgentAction::Move));
        assert_eq!(parsed.direction, Some(DirectionKind::North));
    }

    #[test]
    fn test_parse_building_build() {
        let parsed = parse_voice_text("tower build");
        assert_eq!(parsed.action, Some(AgentAction::Build));
        assert_eq!(parsed.building, Some(BuildingKind::Tower));
    }

    #[test]
    fn test_parse_strips_punctuation() {
        let parsed = parse_voice_text("All attack!");
        assert_eq!(parsed.action, Some(AgentAction::Attack));
        assert_eq!(parsed.selector, Some(SelectorKind::All));
    }

    #[test]
    fn test_parse_no_action() {
        let parsed = parse_voice_text("hisser north");
        assert_eq!(parsed.action, None);
        assert_eq!(parsed.unit_filter, Some(UnitKind::Hisser));
        assert_eq!(parsed.direction, Some(DirectionKind::North));
    }

    #[test]
    fn test_parse_whisper_noise_ignored() {
        // Whisper sometimes adds filler words
        let parsed = parse_voice_text("um attack the enemy");
        assert_eq!(parsed.action, Some(AgentAction::Attack));
    }

    #[test]
    fn test_parse_complex_command() {
        let parsed = parse_voice_text("army move south");
        assert_eq!(parsed.action, Some(AgentAction::Move));
        assert_eq!(parsed.selector, Some(SelectorKind::Army));
        assert_eq!(parsed.direction, Some(DirectionKind::South));
    }

    #[test]
    fn test_parse_cancel_resets() {
        let parsed = parse_voice_text("hisser cancel stop");
        // Cancel clears hisser, then stop is parsed fresh
        assert_eq!(parsed.action, Some(AgentAction::Stop));
        assert_eq!(parsed.unit_filter, None);
    }

    // --- Expanded building alias tests ---

    #[test]
    fn test_classify_generic_role_aliases() {
        // Generic role names map to the correct voice BuildingKind
        assert_eq!(
            classify_keyword("tech"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        assert_eq!(
            classify_keyword("technology"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        // "research" and "upgrade" now map to Agent(Research)
        assert_eq!(
            classify_keyword("research"),
            KeywordRole::Agent(AgentAction::Research)
        );
        assert_eq!(
            classify_keyword("upgrade"),
            KeywordRole::Agent(AgentAction::Research)
        );
        assert_eq!(
            classify_keyword("lab"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("defense"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("turret"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("supply"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("population"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("garrison"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
        assert_eq!(
            classify_keyword("bunker"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
        assert_eq!(
            classify_keyword("depot"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("economy"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("training"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("headquarters"),
            KeywordRole::Building(BuildingKind::Box)
        );
        assert_eq!(
            classify_keyword("hq"),
            KeywordRole::Building(BuildingKind::Box)
        );
    }

    #[test]
    fn test_parse_build_a_phrasing() {
        // "build a server" → Build + Rack ("a" is unrecognized, skipped)
        let parsed = parse_voice_text("build a server");
        assert_eq!(parsed.action, Some(AgentAction::Build));
        assert_eq!(parsed.building, Some(BuildingKind::Rack));
    }

    #[test]
    fn test_parse_build_tech() {
        let parsed = parse_voice_text("build tech");
        assert_eq!(parsed.action, Some(AgentAction::Build));
        assert_eq!(parsed.building, Some(BuildingKind::Rack));
    }

    #[test]
    fn test_parse_build_supply() {
        let parsed = parse_voice_text("build supply");
        assert_eq!(parsed.action, Some(AgentAction::Build));
        assert_eq!(parsed.building, Some(BuildingKind::Supply));
    }

    #[test]
    fn test_parse_build_garrison() {
        let parsed = parse_voice_text("build garrison");
        assert_eq!(parsed.action, Some(AgentAction::Build));
        assert_eq!(parsed.building, Some(BuildingKind::Garrison));
    }

    #[test]
    fn test_classify_catgpt_building_aliases() {
        assert_eq!(
            classify_keyword("server"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        assert_eq!(
            classify_keyword("scratching"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("litter"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("laser"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("pointer"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("flap"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
        assert_eq!(
            classify_keyword("fish"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
    }

    #[test]
    fn test_classify_clawed_building_aliases() {
        assert_eq!(
            classify_keyword("nesting"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("vault"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("gnaw"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("warren"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("squeak"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("mousehole"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
    }

    #[test]
    fn test_classify_seekers_building_aliases() {
        assert_eq!(
            classify_keyword("hollow"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("burrow"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("tap"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        assert_eq!(
            classify_keyword("slag"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("deep"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("bulwark"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
    }

    #[test]
    fn test_classify_murder_building_aliases() {
        assert_eq!(
            classify_keyword("rookery"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("carrion"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("antenna"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        assert_eq!(
            classify_keyword("panopticon"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("nest"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("thorn"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
    }

    #[test]
    fn test_classify_llama_building_aliases() {
        assert_eq!(
            classify_keyword("chop"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("scrap"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("tinker"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("trash"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("tetanus"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("relay"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
    }

    #[test]
    fn test_classify_croak_building_aliases() {
        assert_eq!(
            classify_keyword("spawning"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("pool"),
            KeywordRole::Building(BuildingKind::Barracks)
        );
        assert_eq!(
            classify_keyword("lily"),
            KeywordRole::Building(BuildingKind::Refinery)
        );
        assert_eq!(
            classify_keyword("sunken"),
            KeywordRole::Building(BuildingKind::Rack)
        );
        assert_eq!(
            classify_keyword("fossil"),
            KeywordRole::Building(BuildingKind::Post)
        );
        assert_eq!(
            classify_keyword("reed"),
            KeywordRole::Building(BuildingKind::Supply)
        );
        assert_eq!(
            classify_keyword("spore"),
            KeywordRole::Building(BuildingKind::Tower)
        );
        assert_eq!(
            classify_keyword("tidal"),
            KeywordRole::Building(BuildingKind::Garrison)
        );
    }

    // --- New voice command expansion tests ---

    #[test]
    fn test_classify_ability_keywords() {
        assert_eq!(
            classify_keyword("zoomies"),
            KeywordRole::Ability(AbilityId::Zoomies)
        );
        assert_eq!(
            classify_keyword("zoom"),
            KeywordRole::Ability(AbilityId::Zoomies)
        );
        assert_eq!(
            classify_keyword("loaf"),
            KeywordRole::Ability(AbilityId::LoafMode)
        );
        assert_eq!(
            classify_keyword("spite"),
            KeywordRole::Ability(AbilityId::SpiteCarry)
        );
        assert_eq!(
            classify_keyword("nap"),
            KeywordRole::Ability(AbilityId::SiegeNap)
        );
        assert_eq!(
            classify_keyword("powernap"),
            KeywordRole::Ability(AbilityId::SiegeNap)
        );
        assert_eq!(
            classify_keyword("shadow"),
            KeywordRole::Ability(AbilityId::ShadowNetwork)
        );
        assert_eq!(
            classify_keyword("booby"),
            KeywordRole::Ability(AbilityId::BoobyTrap)
        );
        assert_eq!(
            classify_keyword("tunnel"),
            KeywordRole::Ability(AbilityId::TunnelNetwork)
        );
        assert_eq!(
            classify_keyword("uplink"),
            KeywordRole::Ability(AbilityId::LeChatUplink)
        );
    }

    #[test]
    fn test_classify_new_action_keywords() {
        assert_eq!(
            classify_keyword("use"),
            KeywordRole::Agent(AgentAction::UseAbility)
        );
        assert_eq!(
            classify_keyword("select"),
            KeywordRole::Agent(AgentAction::Select)
        );
        assert_eq!(
            classify_keyword("deselect"),
            KeywordRole::Agent(AgentAction::Deselect)
        );
        assert_eq!(
            classify_keyword("set"),
            KeywordRole::Agent(AgentAction::SetGroup)
        );
        assert_eq!(
            classify_keyword("abort"),
            KeywordRole::Agent(AgentAction::Cancel)
        );
    }

    #[test]
    fn test_classify_upgrade_keywords() {
        assert_eq!(
            classify_keyword("damage"),
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        );
        assert_eq!(
            classify_keyword("claws"),
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        );
        assert_eq!(
            classify_keyword("fangs"),
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        );
        assert_eq!(
            classify_keyword("talons"),
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        );
        assert_eq!(
            classify_keyword("teeth"),
            KeywordRole::Upgrade(UpgradeCategory::Damage)
        );
        assert_eq!(
            classify_keyword("health"),
            KeywordRole::Upgrade(UpgradeCategory::Health)
        );
        assert_eq!(
            classify_keyword("armor"),
            KeywordRole::Upgrade(UpgradeCategory::Health)
        );
        assert_eq!(
            classify_keyword("fur"),
            KeywordRole::Upgrade(UpgradeCategory::Health)
        );
        assert_eq!(
            classify_keyword("hide"),
            KeywordRole::Upgrade(UpgradeCategory::Health)
        );
        assert_eq!(
            classify_keyword("plumage"),
            KeywordRole::Upgrade(UpgradeCategory::Health)
        );
        assert_eq!(
            classify_keyword("speed"),
            KeywordRole::Upgrade(UpgradeCategory::Speed)
        );
        assert_eq!(
            classify_keyword("paws"),
            KeywordRole::Upgrade(UpgradeCategory::Speed)
        );
        assert_eq!(
            classify_keyword("wings"),
            KeywordRole::Upgrade(UpgradeCategory::Speed)
        );
        assert_eq!(
            classify_keyword("mucus"),
            KeywordRole::Upgrade(UpgradeCategory::Speed)
        );
    }

    #[test]
    fn test_parse_train_hisser() {
        let parsed = parse_voice_text("train hisser");
        assert_eq!(parsed.action, Some(AgentAction::Train));
        assert_eq!(parsed.unit_filter, Some(UnitKind::Hisser));
    }

    #[test]
    fn test_parse_bare_zoomies() {
        // Bare ability keyword auto-sets UseAbility
        let parsed = parse_voice_text("zoomies");
        assert_eq!(parsed.action, Some(AgentAction::UseAbility));
        assert_eq!(parsed.ability, Some(AbilityId::Zoomies));
    }

    #[test]
    fn test_parse_use_loaf() {
        let parsed = parse_voice_text("use loaf");
        assert_eq!(parsed.action, Some(AgentAction::UseAbility));
        assert_eq!(parsed.ability, Some(AbilityId::LoafMode));
    }

    #[test]
    fn test_parse_gather() {
        let parsed = parse_voice_text("gather");
        assert_eq!(parsed.action, Some(AgentAction::Gather));
    }

    #[test]
    fn test_parse_workers_gather() {
        let parsed = parse_voice_text("workers gather");
        assert_eq!(parsed.action, Some(AgentAction::Gather));
        assert_eq!(parsed.selector, Some(SelectorKind::Workers));
    }

    #[test]
    fn test_parse_group_one_recall() {
        // "group one" with no action → should set group_number, no action
        let parsed = parse_voice_text("group one");
        assert_eq!(parsed.action, None);
        assert_eq!(parsed.group_number, Some(1));
        assert_eq!(parsed.selector, Some(SelectorKind::Group));
    }

    #[test]
    fn test_parse_set_group_two() {
        let parsed = parse_voice_text("set group two");
        assert_eq!(parsed.action, Some(AgentAction::SetGroup));
        assert_eq!(parsed.group_number, Some(2));
    }

    #[test]
    fn test_parse_abort() {
        let parsed = parse_voice_text("abort");
        assert_eq!(parsed.action, Some(AgentAction::Cancel));
    }

    #[test]
    fn test_parse_research_damage() {
        let parsed = parse_voice_text("research damage");
        assert_eq!(parsed.action, Some(AgentAction::Research));
        assert_eq!(parsed.upgrade, Some(UpgradeCategory::Damage));
    }

    #[test]
    fn test_parse_upgrade_speed() {
        let parsed = parse_voice_text("upgrade speed");
        assert_eq!(parsed.action, Some(AgentAction::Research));
        assert_eq!(parsed.upgrade, Some(UpgradeCategory::Speed));
    }

    #[test]
    fn test_parse_research_claws() {
        let parsed = parse_voice_text("research claws");
        assert_eq!(parsed.action, Some(AgentAction::Research));
        assert_eq!(parsed.upgrade, Some(UpgradeCategory::Damage));
    }

    #[test]
    fn test_parse_select_hisser() {
        let parsed = parse_voice_text("select hisser");
        assert_eq!(parsed.action, Some(AgentAction::Select));
        assert_eq!(parsed.unit_filter, Some(UnitKind::Hisser));
    }

    #[test]
    fn test_parse_deselect() {
        let parsed = parse_voice_text("deselect");
        assert_eq!(parsed.action, Some(AgentAction::Deselect));
    }

    #[test]
    fn test_cancel_still_resets_midphrase() {
        // "cancel" (Meta) still resets mid-phrase — not confused with AgentAction::Cancel
        let parsed = parse_voice_text("hisser cancel stop");
        assert_eq!(parsed.action, Some(AgentAction::Stop));
        assert_eq!(parsed.unit_filter, None);
    }

    #[test]
    fn test_resolve_upgrade_catgpt_damage() {
        assert_eq!(
            resolve_upgrade(Faction::CatGpt, UpgradeCategory::Damage),
            Some(UpgradeType::SharperClaws)
        );
    }

    #[test]
    fn test_resolve_upgrade_catgpt_health() {
        assert_eq!(
            resolve_upgrade(Faction::CatGpt, UpgradeCategory::Health),
            Some(UpgradeType::ThickerFur)
        );
    }

    #[test]
    fn test_resolve_upgrade_catgpt_speed_is_none() {
        // CatGpt has SiegeTraining in slot [2], not a speed upgrade
        assert_eq!(
            resolve_upgrade(Faction::CatGpt, UpgradeCategory::Speed),
            None
        );
    }

    #[test]
    fn test_resolve_upgrade_murder_speed() {
        assert_eq!(
            resolve_upgrade(Faction::TheMurder, UpgradeCategory::Speed),
            Some(UpgradeType::SwiftWings)
        );
    }

    #[test]
    fn test_resolve_upgrade_clawed_speed() {
        assert_eq!(
            resolve_upgrade(Faction::TheClawed, UpgradeCategory::Speed),
            Some(UpgradeType::QuickPaws)
        );
    }

    #[test]
    fn test_resolve_upgrade_croak_health() {
        assert_eq!(
            resolve_upgrade(Faction::Croak, UpgradeCategory::Health),
            Some(UpgradeType::TougherHide)
        );
    }

    #[test]
    fn test_resolve_upgrade_croak_damage_is_none() {
        // Croak has TougherHide (health), SlickerMucus (speed), AmphibianAgility (special)
        assert_eq!(
            resolve_upgrade(Faction::Croak, UpgradeCategory::Damage),
            None
        );
    }

    #[test]
    fn test_resolve_upgrade_seekers_speed_is_none() {
        // Seekers have SteadyStance, not a speed upgrade
        assert_eq!(
            resolve_upgrade(Faction::SeekersOfTheDeep, UpgradeCategory::Speed),
            None
        );
    }

    #[test]
    fn test_parse_train_alone_defaults_to_worker() {
        // "train" without a unit keyword defaults to worker in voice_intent_system
        let parsed = parse_voice_text("train");
        assert_eq!(parsed.action, Some(AgentAction::Train));
        assert_eq!(parsed.unit_filter, None); // resolved at system level
    }

    #[test]
    fn test_parse_research_alone_no_upgrade() {
        // "research" without category keyword — no upgrade set
        let parsed = parse_voice_text("research");
        assert_eq!(parsed.action, Some(AgentAction::Research));
        assert_eq!(parsed.upgrade, None);
    }

    #[test]
    fn test_resolve_upgrade_llama() {
        assert_eq!(
            resolve_upgrade(Faction::Llama, UpgradeCategory::Damage),
            Some(UpgradeType::RustyFangs)
        );
        assert_eq!(
            resolve_upgrade(Faction::Llama, UpgradeCategory::Health),
            Some(UpgradeType::ScrapPlating)
        );
        assert_eq!(
            resolve_upgrade(Faction::Llama, UpgradeCategory::Speed),
            Some(UpgradeType::NimblePaws)
        );
    }
}
