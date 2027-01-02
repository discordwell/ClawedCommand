//! The words. Every table is rows of phrases with what they mean; to teach
//! the game a new way of saying something, add it to a row. A phrase may be
//! several words long; the longest one that fits wins, and among equals the
//! table that comes first in [`static_rows`]. Plurals and verb forms are
//! found without rows of their own ("hissers", "attacking").

use std::sync::OnceLock;

use cc_core::abilities::AbilityId;
use cc_core::components::{BuildingKind, Faction, ResourceType, UnitKind, UpgradeType};
use cc_core::hero::HeroId;
use cc_sim::ai::fsm::{FactionMap, faction_map};

use super::field::Side;
use super::read::Way;
use crate::intent::{BuildingKind as Role, UNIT_NAMES, UpgradeCategory};

/// What one word or phrase means.
#[derive(Debug, Clone, PartialEq)]
pub enum Word {
    Verb(Verb),
    /// People of mine as a crowd: "everyone", "army", "workers".
    Crowd(Crowd),
    Kind(UnitKind),
    /// "scouts", "a scout": whoever scouts for this army.
    ScoutKind,
    Hero(HeroId),
    Quality(Quality),
    Foe(Foe),
    /// An animal both sides may have: "mice", "cats", "crows".
    Animal(Faction),
    Place(PlaceWord),
    /// A direction; `true` when it was said as left, right, up or down.
    Side(Side, bool),
    /// Forward or back, seen from where they stand.
    Ahead(bool),
    /// A building by its job: "barracks", "tower".
    House(Role),
    /// A building by the name on it: "cat tree", "seed vault".
    Building(BuildingKind),
    Goods(Goods),
    Upgrade(UpgradeCategory),
    /// An upgrade by the name it has in this army: "siege training".
    Invention(UpgradeType),
    /// Index into the names the field brings: a place, an ability, a building.
    OfField(usize),
    Number(usize),
    Half,
    Few,
    Rest,
    One,
    Mine,
    Theirs,
    The,
    Pronoun(Pronoun),
    Prep(Prep),
    /// "From behind", "from both sides".
    From(&'static [Way]),
    And,
    Then,
    Except,
    Not,
    If,
    Until,
    Always,
    /// Says nothing: "please", "now".
    Filler,
    Comma,
    Stop,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Attack,
    Go,
    Come,
    /// Take people somewhere: "send", "bring".
    Send,
    /// Someone does something: "tell the hissers to hold".
    Have,
    /// "take the pond", "take the hissers home".
    Take,
    Retreat,
    /// A few steps, out of the fight.
    StepBack,
    Hold,
    Stop,
    Guard,
    Follow,
    Spread,
    Regroup,
    Scout,
    Flank,
    Patrol,
    Cross,
    Hide,
    Gather,
    Build,
    Train,
    Research,
    Use,
    Select,
    Deselect,
    SetGroup,
    Cancel,
    Rally,
    Heal,
    Rest,
    Wait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crowd {
    Everyone,
    /// Everyone who is not a worker.
    Fighters,
    Workers,
    Heroes,
    /// "group two": the number follows.
    Group,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Hurt,
    Healthy,
    Idle,
    Selected,
    Big,
    Small,
    Fast,
    Slow,
    Ranged,
    Melee,
    Flying,
    Near,
    Far,
    /// "The second pond", "the other pond": not the one next to us.
    Second,
    /// "The other hissers": not those who were told something already.
    Other,
    /// "The cats at the north pond": who stands there.
    By(Stand),
}

/// A place that tells who is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    Named(usize),
    Place(PlaceWord),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foe {
    Any,
    Leader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceWord {
    Pond,
    Lake,
    River,
    /// Any water: "the shore".
    Shore,
    Ruins,
    Woods,
    Bridge,
    Ford,
    Hill,
    /// Where one walks up: a ramp or steps.
    Ramp,
    Road,
    Middle,
    Corner,
    Base,
    TheirBase,
    Camp,
    Front,
    Here,
    Start,
    Goal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goods {
    Any,
    Only(ResourceType),
    /// Food from a bush.
    Berries,
    /// Food from a pond.
    Fish,
    /// Jinx's bombs: pink bags that only a magpie can carry off.
    Glitter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pronoun {
    /// "me", "us": the hero the player is, or the camera.
    Me,
    /// "you": whoever is listening.
    You,
    Them,
    It,
    /// "anyone", "someone".
    Anyone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prep {
    To,
    At,
    Near,
    Behind,
    With,
    From,
    For,
    Of,
}

type Rows<T> = &'static [(T, &'static [&'static str])];

const VERBS: Rows<Verb> = &[
    (Verb::Attack, &[
        "attack", "fight", "kill", "kill off", "destroy", "smash", "crush", "bite", "claw", "scratch",
        "hit", "open", "open up", "shoot", "shoot at", "fire", "fire at", "open fire", "open fire on", "engage", "charge",
        "charge at", "charge into", "assault", "siege", "lay siege to", "ambush", "eat", "get rid of",
        "take out", "take down", "finish", "finish off", "wipe out", "beat", "beat up", "defeat",
        "eliminate", "go after", "go for", "chase", "catch", "hunt", "hunt down", "strike", "raid", "focus",
        "focus on", "focus fire", "focus fire on", "concentrate on", "target", "gang up on", "jump on",
        "pounce", "pounce on", "rush", "slap", "punch", "bonk", "stab", "tear up", "maul", "invade",
        "conquer", "murder them", "sic em", "sic", "murder", "deal with", "attack move",
        "all out attack", "counter attack", "counterattack", "counter", "use everything", "use everything we have", "use everything you have", "use everything we got", "use everything weve got", "throw everything we have at", "give it everything", "give them everything", "throw everything at", "annoy", "harass", "distract", "pester", "bother", "tease", "neutralize", "snipe", "crush", "smack", "kick", "silence", "intercept", "rip", "rip to pieces", "tear to pieces", "shred", "batter", "thrash", "wallop", "hammer", "knock out", "rip apart", "tear apart", "rip up", "sit on", "pile on", "pile onto", "pile in on", "dogpile", "mob", "spit", "spit at", "spit on", "hiss at", "break", "break down", "break up", "break through", "break open", "tear down", "knock down", "kick down", "pull down", "demolish", "wreck", "whack", "go get", "fight back",
        "bring down", "clear", "clear out", "teach a lesson", "push into", "roast", "ruin their day",
        "shell", "bombard", "burn", "burn down", "torch", "toast", "fry", "grill", "zap", "tase", "blast", "bash", "thump", "clobber",
        "pummel", "squash", "squish", "scare off", "drive off", "drive away", "chase off", "chase away", "swat",
    ]),
    (Verb::Go, &[
        "go", "goes", "move", "walk", "run", "run up", "walk up", "sneak up", "tiptoe", "tip toe", "creep", "creep up", "slink", "stalk", "tread", "pad", "wander", "march", "head", "advance", "proceed", "travel", "swim", "sneak",
        "get to", "go over", "move over", "head over", "relocate", "push", "push on", "push up",
        "press on", "sprint", "step", "fly", "go up", "go down", "move up", "move down", "crawl",
        "head out", "set off", "move out", "roll out", "get going", "get moving", "position yourselves",
        "position", "occupy", "stand", "visit", "climb", "climb up", "turn", "spin",
        "see", "go see", "go and see", "go and see what", "see what", "go and talk to", "go ask", "go and ask",
    ]),
    (Verb::Come, &["come", "come over", "get over", "return to me", "gather round", "get your tails over"]),
    (Verb::Send, &["send", "bring", "pull", "draw", "haul", "lead", "escort to", "dispatch", "deploy", "put", "place", "drag", "steer", "guide"]),
    (Verb::Have, &["have", "tell", "let", "make", "get", "order", "ask", "command", "want", "need", "instruct"]),
    (Verb::Take, &["take", "capture", "seize", "secure", "take over", "take back", "claim", "grab"]),
    (Verb::Retreat, &[
        "retreat", "fall back", "pull back", "pull out", "back off", "back up", "back away", "get back",
        "go back", "come back", "run away", "withdraw", "flee", "escape", "go home", "come home",
        "head home", "head back", "move back", "get out", "get out of there", "get out of here", "run for it",
        "run for your lives", "bail", "bail out", "disengage", "retire", "abort mission", "fallback", "comeback",
        "pullback", "save yourselves", "return", "return to base", "return home", "leave", "bring home",
        "stay away", "keep away", "get away", "stay clear", "stay out", "keep out", "avoid", "run back", "hurry back", "rush back", "get yourselves back", "turn back", "keep back", "stay back", "hold back", "skedaddle",
    ]),
    (Verb::StepBack, &[
        "step back", "stand back", "step aside", "step away", "take a step back", "back up a bit", "back off a bit", "back up a little",
        "back off a little", "move back a bit", "move back a little", "fall back a bit", "fall back a little", "pull back a bit",
        "pull back a little", "go back a bit", "go back a little", "a bit back", "a little back",
    ]),
    (Verb::Hold, &[
        "hold", "hold position", "hold the line", "hold your ground", "hold your position", "hold still",
        "stand your ground", "stand ground", "stand still", "stay", "stay put", "stay there", "stay here",
        "wait here", "wait there", "hold fire", "hold your fire", "dig in", "hold them off", "hold them back",
        "do not move", "dont move", "dont go", "keep still", "sit", "block", "camp out",
        "defend yourselves", "hold on", "hold it", "hold your horses", "brace", "stand firm", "man the line",
        "dont chase", "dont attack", "dont engage", "dont fight", "dont shoot", "never retreat", "do not retreat",
        "dont retreat", "dont run", "stand by", "let them come", "let them come to us", "let them come closer",
    ]),
    (Verb::Stop, &[
        "stop", "halt", "freeze", "cease", "cease fire", "stop moving", "stop attacking", "stop fighting",
        "stop that", "stop it", "stop everything", "quit it", "whoa", "enough", "knock it off", "chill",
        "relax", "calm down", "take a break", "stand down", "sit down", "lie down", "settle down", "slow down",
    ]),
    (Verb::Guard, &[
        "guard", "defend", "protect", "watch over", "look after", "cover", "shield", "escort", "take care of",
        "keep safe", "babysit", "bodyguard", "keep an eye on", "stand guard", "stand watch", "secure the area",
        "dont let die", "save", "dont lose", "stay close to", "keep close to", "watch his back", "watch her back", "watch their back", "help", "help out", "rescue", "aid", "come help", "go help", "come and help", "go and help", "stay with", "stick with", "fortify", "dont let anyone cross", "dont let anybody cross", "dont let them cross", "dont let anyone over", "dont let them over", "dont let anyone through", "dont let anybody through", "dont let them through", "dont let anyone past", "let nobody cross", "let nobody over", "let nobody through", "nobody crosses",
    ]),
    (Verb::Follow, &["catch up", "catch up with", "follow", "go with", "go along with", "tail", "trail", "shadow", "accompany", "keep up with", "stick to"]),
    (Verb::Spread, &[
        "spread out", "spread", "split up", "scatter", "disperse", "fan out", "dont bunch up", "space out",
        "make some room", "split",
    ]),
    (Verb::Regroup, &[
        "form a line", "form ranks", "fall in",
        "regroup", "group up", "form up", "assemble", "get together", "stick together", "bunch up", "huddle",
        "line up", "stay together", "gather up", "gather together", "meet", "meet up", "converge", "unite",
        "gather here", "muster", "close ranks", "get in formation", "formation",
    ]),
    (Verb::Scout, &[
        "count", "peek", "peek at", "have a peek", "take a peek", "listen", "listen in", "listen to", "scout", "scout ahead", "explore", "look around", "have a look", "take a look", "check out", "check",
        "investigate", "search", "recon", "find out", "spy", "spy on", "look at", "look for", "find", "find the enemy",
        "find them", "see whats there", "inspect", "patrol ahead", "sniff around", "scout around", "scout out",
    ]),
    (Verb::Flank, &[
        "flank", "outflank", "go around", "go round", "circle around", "sneak around", "sneak round", "circle round", "surround", "encircle",
        "sneak up on", "get behind", "go behind", "circle", "hem in", "pincer", "pincer attack", "take the long way round", "go the long way round", "take the long way around", "go the long way around", "the long way round", "the long way around",
    ]),
    (Verb::Patrol, &["patrol", "walk up and down", "make rounds", "do rounds", "keep watch"]),
    (Verb::Cross, &["cross", "cross over", "get across", "go across", "swim across", "go over the bridge", "ford"]),
    (Verb::Hide, &["hide", "take cover", "get to cover", "lay low", "lie low", "find cover", "seek cover", "duck"]),
    (Verb::Gather, &[
        "gather", "harvest", "mine", "collect", "farm", "fish", "forage", "work", "get to work", "go to work",
        "make money", "dig", "dig up", "dig out", "scrounge", "chop", "pick up", "clean up", "tidy up", "fetch", "remove", "steal",
    ]),
    (Verb::Build, &["build", "construct", "set up", "erect", "make a building", "rebuild", "put up", "build up", "throw up", "put together", "slap together", "put down", "raise", "expand"]),
    (Verb::Train, &[
        "train", "recruit", "hire", "produce", "spawn", "make more", "get more", "build more", "train more",
        "reinforce", "reinforcements", "send reinforcements", "summon", "breed", "create", "give me", "buy",
        "more", "train up", "get us", "crank out", "pump out", "adopt",
    ]),
    (Verb::Research, &["research", "upgrade", "study", "invent", "improve", "learn", "level up", "develop"]),
    (Verb::Use, &["use", "activate", "cast", "trigger", "do the", "unleash", "deploy your", "throw", "fire up",
        "cough", "cough up", "hack up", "barf", "barf up", "puke", "spit out", "drop the", "drop a", "drop some", "drop your",
        "plant", "plant a", "bury", "bury a", "lay a", "lay the", "let out a", "let out your"]),
    (Verb::Select, &["select", "pick", "choose", "highlight", "show me"]),
    (Verb::Deselect, &["deselect", "unselect", "clear selection"]),
    (Verb::SetGroup, &["set group", "make group", "assign group", "set", "call them group", "call this group"]),
    (Verb::Cancel, &["cancel", "abort", "never mind", "nevermind", "forget it", "forget that", "cancel that", "scratch that", "undo", "belay that"]),
    (Verb::Rally, &["rally", "rally at", "rally to", "set rally point", "set a rally point", "set the rally point", "set our rally point", "set rally", "put the rally point", "move the rally point", "change the rally point", "rally point", "rally point to", "meeting point"]),
    (Verb::Heal, &["heal", "heal up", "recover", "recuperate", "patch up", "mend", "fix up", "repair", "cure"]),
    (Verb::Rest, &["have a rest", "take a rest", "rest up", "get some rest", "get some sleep"]),
    (Verb::Wait, &["wait", "wait for", "hang on", "pause for"]),
];

/// What the aimed tricks are called besides their own names, while somebody is
/// there who can do them. No verb is needed: "mark the big one", "bomb them".
pub const TRICKS: Rows<AbilityId> = &[
    (AbilityId::Hairball, &[
        "hair ball", "furball", "fur ball", "fur", "hair", "wall of fur", "wall of hair", "fur wall", "hairball wall",
    ]),
    (AbilityId::FruitDrop, &[
        "fruit", "melon", "watermelon", "water melon", "bomb", "carpet bomb", "fruit bomb", "drop fruit", "drop melons",
        "air strike", "airstrike",
    ]),
    (AbilityId::Tag, &[
        "mark", "put a target on", "pin a target on", "put a sign on", "put the target on", "single out", "paint",
    ]),
    (AbilityId::BoobyTrap, &[
        "trap", "booby trap", "plant a bomb", "bury a bomb", "lay a bomb", "set a bomb", "hide a bomb", "land mine", "landmine",
    ]),
    (AbilityId::Override, &[
        "hack", "hack into", "hijack", "mind control", "take control of", "brainwash", "possess", "reprogram",
        "remote control",
    ]),
    (AbilityId::SonicBarrage, &[
        "scream", "scream at", "shriek", "shriek at", "yell at", "shout at", "blow away", "blow back", "blow them away",
        "blow them back", "sonic", "barrage", "sonic boom",
    ]),
];

const CROWDS: Rows<Crowd> = &[
    (Crowd::Everyone, &[
        "all", "everyone", "everybody", "everybody up", "everyone up", "all up", "all units", "all of you", "all of us", "guys", "you guys", "troops",
        "team", "squad", "gang", "kitty", "kitties", "kittens", "folks", "people", "you all", "yall", "all yall",
        "boys", "girls", "lads", "ladies", "units", "friends", "my friends", "whole army", "entire army",
        "whole team", "whole gang", "whole squad", "crew", "gentlecats", "comrades", "everycat", "both of you",
        "party", "my people", "both", "each of you", "all cats", "all my cats", "my cats", "all my units",
        "everything", "everything we have", "everything you have", "everything weve got", "everything youve got", "everything you got", "the lot of you", "every unit", "every cat", "each unit",
    ]),
    (Crowd::Fighters, &[
        "army", "soldiers", "fighters", "warriors", "forces", "combat units", "military", "the army", "defenders",
        "strike team", "garrison", "infantry",
    ]),
    (Crowd::Workers, &["workers", "worker", "peasants", "peons", "villagers", "drones", "harvesters", "collectors", "builders", "builder", "gatherers", "laborers", "miners", "farmers"]),
    (Crowd::Heroes, &["heroes", "hero", "officers", "named ones"]),
    (Crowd::Group, &["group", "control group", "squad number", "group number", "team number"]),
];

/// More ways to name a kind than [`UNIT_NAMES`]; for typed words and clean
/// speech, where nothing has to be guessed.
const NICKNAMES: Rows<UnitKind> = &[
    (UnitKind::Chonk, &["fat ones", "fat one", "fat cats", "fat cat", "fatties", "fluffy ones", "fluffies", "fat cat", "fatty", "chunky", "chunk", "chonker", "chonkers", "fatso", "big boy", "big boi"]),
    (UnitKind::Hisser, &["spitter", "spitters", "hissy", "hiss", "spit cat"]),
    (UnitKind::Nuisance, &["nuisance cat", "annoying one", "annoying cat", "brat"]),
    (UnitKind::FlyingFox, &["flying fox", "bat", "fruit bat"]),
    (UnitKind::Yowler, &["singer", "screamer", "yowling cat"]),
    (UnitKind::Mouser, &["ninja", "sneaky one", "sneaky cat", "stealth cat"]),
    (UnitKind::Catnapper, &["cat napper", "sleeper", "sleepy one", "sleepy cat", "siege cat"]),
    (UnitKind::FerretSapper, &["ferret sapper", "ferret", "demolition ferret", "bomber"]),
    (UnitKind::MechCommander, &["robot", "big robot", "cat robot", "mech commander", "mech cat", "robot", "robot cat"]),
    (UnitKind::Pawdler, &["worker cat"]),
    (UnitKind::CorvusRex, &["corvus rex"]),
    (UnitKind::WarrenMarshal, &["warren marshal"]),
    (UnitKind::GlitchRat, &["glitch rat"]),
    (UnitKind::PatchPossum, &["patch possum", "possum"]),
    (UnitKind::GreaseMonkey, &["grease monkey"]),
    (UnitKind::Magpike, &["magpie", "magpies"]),
    (UnitKind::DeadDropUnit, &["dead drop"]),
    (UnitKind::HeapTitan, &["heap titan"]),
    (UnitKind::DumpsterDiver, &["dumpster diver"]),
    (UnitKind::JunkyardKing, &["junkyard king"]),
    (UnitKind::MurkCommander, &["murk commander"]),
    (UnitKind::Quillback, &["hedgehog", "porcupine"]),
    (UnitKind::Cragback, &["armadillo", "artillery", "catapult"]),
    (UnitKind::Leapfrog, &["leap frog"]),
];

/// [`UNIT_NAMES`] a typed sentence means otherwise ("drop everything", "tin
/// shell"); their longer names are in [`NICKNAMES`].
const NOT_TYPED: &[&str] = &["drop", "shell", "patch", "brood", "bog", "grease", "plague", "junkyard"];

const HEROES: Rows<HeroId> = &[
    (HeroId::Kelpie, &["kelpie", "otter", "the otter", "little otter", "our otter", "captain otter", "kelp", "kelpy", "kelpi"]),
    (HeroId::FelixNine, &["felix nine", "felix", "commander felix", "commander felix nine", "felix 9"]),
    (HeroId::Thimble, &["thimble"]),
    (HeroId::MotherGranite, &["mother granite", "granite", "mother", "old granite"]),
    (HeroId::RexSolstice, &["rex solstice", "rex", "solstice"]),
    (HeroId::KingRingtail, &["king ringtail", "ringtail", "king", "the king", "your majesty"]),
    (HeroId::TheEternal, &["the eternal", "eternal"]),
    (HeroId::Patches, &["patches", "calico"]),
    (HeroId::Ironjaw, &["ironjaw", "iron jaw", "jaw"]),
    (HeroId::Jinx, &["jinx", "jinks", "the magpie", "thief", "the thief"]),
    (HeroId::KellFisher, &["kell fisher", "kell"]),
    (HeroId::RexHarmon, &["rex harmon", "harmon"]),
    (HeroId::Lorraine, &["lorraine"]),
];

const QUALITIES: Rows<Quality> = &[
    (Quality::Hurt, &[
        "hurt", "wounded", "injured", "damaged", "bleeding", "dying", "low health", "low hp", "low on health",
        "on low health", "almost dead", "half dead", "nearly dead", "about to die", "in trouble", "limping", "low",
        "weakened", "badly hurt", "in pain", "sick",
    ]),
    (Quality::Healthy, &["healthy", "fresh", "unhurt", "at full health", "uninjured", "full health"]),
    (Quality::Idle, &["who isnt fighting", "who is not fighting", "who arent fighting", "not fighting", "who does nothing", 
        "idle", "lazy", "bored", "unemployed", "doing nothing", "free", "standing around", "waiting", "not busy",
        "inactive", "sleeping", "asleep",
    ]),
    (Quality::Selected, &["selected", "chosen", "highlighted", "i selected", "i picked"]),
    (Quality::Big, &[
        "big", "biggest", "huge", "large", "largest", "strong", "strongest", "fat", "fattest", "heavy", "heavies",
        "tough", "toughest", "tank", "tanks", "giant", "massive", "scariest", "scary", "most dangerous", "dangerous",
    ]),
    (Quality::Small, &["small", "smallest", "little", "tiny", "weakest", "weak", "smol", "easiest", "easy"]),
    (Quality::Fast, &["fast", "fastest", "quickest", "speedy", "swift"]),
    (Quality::Slow, &["slow", "slowest", "slowpokes"]),
    (Quality::Ranged, &["ranged", "ranged units", "shooters", "archers", "long range", "snipers", "artillery", "gunners", "that shoots", "that shoot", "who shoot", "shooting", "shooter", "with range", "that spits", "that spit"]),
    (Quality::Melee, &["melee", "melee units", "close combat", "front line units", "brawlers", "infantry cats"]),
    (Quality::Flying, &["that flies", "that fly", "who fly", "with wings", "flying", "flyers", "fliers", "airborne", "air force", "air units"]),
    (Quality::Near, &["nearest", "closest", "nearby", "close"]),
    (Quality::Far, &["farthest", "furthest", "far", "distant"]),
    (Quality::Second, &["second nearest", "second closest", "next nearest"]),
];

const FOES: Rows<Foe> = &[
    (Foe::Any, &[
        "last of them", "last ones", "rest of them", "whoever is left", "who is left", "whats left of them", "leftovers", 
        "enemy", "enemies", "bad guys", "bad guy", "baddies", "baddie", "foes", "foe", "hostiles", "hostile",
        "invaders", "raiders", "raider", "monkeys", "monkey", "ferals", "feral", "villains", "opponents",
        "attackers", "intruders", "bastards", "those guys", "enemy units", "enemy army", "enemy forces",
        "opponent", "suckers", "losers", "vermin", "apes", "pack", "opposition", "bad cats", "enemy cats", "invader",
        "targets", "their army", "their units", "sentry", "sentries", "lookout", "lookouts", "picket", "pickets",
        "their guards", "the patrol", "the patrols", "patrols", "their patrol", "their patrols", "a patrol", "enemy patrol", "enemy patrols", "minions", "goons", "thugs",
    ]),
    (Foe::Leader, &[
        "leader", "boss", "chief", "pack leader", "big boss", "their leader", "enemy leader", "commander",
        "their commander", "general", "king", "captain", "marshal", "ringleader", "head honcho", "big bad",
        "their boss", "enemy commander", "enemy boss",
    ]),
];

const ANIMALS: Rows<Faction> = &[
    (Faction::CatGpt, &["cats", "cat"]),
    (Faction::TheClawed, &["mice", "mouse", "clawed", "rodents"]),
    (Faction::SeekersOfTheDeep, &["badgers", "badger", "seekers"]),
    (Faction::TheMurder, &["crows", "crow", "birds", "bird", "ravens", "corvids"]),
    (Faction::Llama, &["raccoons", "raccoon", "racoons", "trash pandas", "llamas"]),
    (Faction::Croak, &["frogs", "frog", "axolotls", "axolotl", "newts", "toads"]),
];

const PLACES: Rows<PlaceWord> = &[
    (PlaceWord::Pond, &["pond", "fish pond", "fishpond", "puddle", "pool"]),
    (PlaceWord::Lake, &["lake"]),
    (PlaceWord::River, &["river", "stream", "creek"]),
    (PlaceWord::Shore, &["water", "shore", "bank", "riverbank", "waterside", "beach", "river bank", "coast", "waterfront"]),
    (PlaceWord::Ruins, &["tiles", "stone tiles", "stone floor", "old stones", "ruins", "ruin", "rubble", "old buildings", "tech ruins", "wreck", "wreckage"]),
    (PlaceWord::Woods, &["forest", "woods", "trees", "wood", "bushes", "bush", "jungle", "grove", "tree line", "treeline"]),
    (PlaceWord::Bridge, &["bridge", "river crossing"]),
    (PlaceWord::Ford, &["crossing", "shallows", "shallow water", "the ford", "choke point", "chokepoint", "choke"]),
    (PlaceWord::Hill, &["hill", "high ground", "ridge", "heights", "plateau", "cliff", "hilltop", "slope"]),
    (PlaceWord::Ramp, &["ramp", "stairs", "stairway", "way up"]),
    (PlaceWord::Road, &["road", "path", "street", "crossroads"]),
    (PlaceWord::Middle, &["middle", "center", "centre", "mid", "middle of the map", "center of the map", "centre of the map", "map center", "midfield"]),
    (PlaceWord::Corner, &["corner", "edge", "corner of the map", "edge of the map", "side of the map"]),
    (PlaceWord::Base, &["base", "home", "headquarters", "hq", "our base", "my base", "home base", "our house", "my house", "our place", "my place", "our home", "our camp", "our side", "safety"]),
    (PlaceWord::TheirBase, &["their base", "enemy base", "the enemys base", "enemies base", "their home", "their hq", "enemy hq", "their headquarters", "their house", "their side", "enemy side", "their buildings", "their building", "enemy building", "enemy buildings", "nearest enemy building", "nearest building", "their houses", "their structures", "their stuff", "their town", "their village"]),
    (PlaceWord::Camp, &["camp", "their camp", "enemy camp", "hideout", "lair", "den"]),
    (PlaceWord::Front, &["front", "front line", "frontline", "front lines", "the action", "the fight", "battle", "the battle", "fight"]),
    (PlaceWord::Here, &["here", "over here", "this way", "there", "over there", "that way", "this spot", "that spot", "my mouse", "the cursor", "cursor", "screen"]),
    (PlaceWord::Start, &["where we started", "where you started", "the start", "start", "starting point", "where we were"]),
    (PlaceWord::Goal, &["goal", "objective", "the marker", "the mark", "the arrow", "target area", "destination", "next spot", "next place", "next stop", "next point", "next marker", "next mark", "next arrow", "next goal", "next position", "next objective"]),
];

/// By the compass.
const SIDES: Rows<Side> = &[
    (Side::North, &["north", "northern", "northwards", "up north"]),
    (Side::South, &["south", "southern", "down south"]),
    (Side::East, &["east", "eastern", "out east"]),
    (Side::West, &["west", "western", "out west"]),
    (Side::NorthEast, &["north east", "northeast", "northeastern"]),
    (Side::NorthWest, &["north west", "northwest", "northwestern"]),
    (Side::SouthEast, &["south east", "southeast", "southeastern"]),
    (Side::SouthWest, &["south west", "southwest", "southwestern"]),
];

/// By the screen.
const SCREEN_SIDES: Rows<Side> = &[
    (Side::North, &["up", "upwards", "top"]),
    (Side::South, &["down", "downwards", "bottom"]),
    (Side::East, &["right", "right side", "the right"]),
    (Side::West, &["left", "left side", "the left"]),
    (Side::NorthEast, &["top right", "upper right", "up right", "up and right", "up and to the right"]),
    (Side::NorthWest, &["top left", "upper left", "up left", "up and left", "up and to the left"]),
    (Side::SouthEast, &["bottom right", "lower right", "down right", "down and right", "down and to the right"]),
    (Side::SouthWest, &["bottom left", "lower left", "down left", "down and left", "down and to the left"]),
];

/// From where somebody is to be attacked, in words that name no side.
const FROM: Rows<&[Way]> = &[
    (&[Way::Left, Way::Right], &[
        "from both sides", "from two sides", "from both directions", "from two directions", "from either side",
        "from both flanks", "on both sides", "on both flanks", "from two fronts", "on two fronts", "from different sides",
        "from different directions", "from opposite sides", "from several sides", "in a pincer", "pincer movement",
    ]),
    (&[Way::Round], &[
        "from all sides", "from every side", "from all directions", "from every direction", "from everywhere",
        "from all around", "from three sides", "from all angles", "from every angle",
    ]),
    (&[Way::Behind], &["from behind", "from the back", "from the rear", "from their back", "in the back", "in the rear", "from the other side"]),
    (&[Way::Front], &["from the front", "head on", "from in front", "frontally"]),
    (&[Way::Left], &["from the side", "from the flank", "from one side", "on the flank", "in the flank", "from a side"]),
];

const AHEAD: Rows<bool> = &[
    (true, &["in front", "up front", "to the front", "forward", "forwards", "ahead", "onward", "onwards", "straight ahead", "straight"]),
    (false, &["back", "backward", "backwards"]),
];

/// The jobs a building does, for players of every faction. The names on the
/// buildings themselves come from the game's own list.
const HOUSES: Rows<Role> = &[
    (Role::Barracks, &[
        "barracks", "barrack", "training building", "training camp", "tree", "army building", "unit building",
        "fighter building", "soldier building", "military building", "unit factory", "factory", "place to train",
        "somewhere to train", "place for fighters", "boot camp", "gym", "dojo",
    ]),
    (Role::Refinery, &[
        "refinery", "resource depot", "depot", "market", "food storage", "storage", "drop off", "granary",
        "food store", "food place", "food building", "food house", "food bank", "store", "storehouse", "warehouse",
        "pantry", "larder", "fridge", "silo", "supermarket", "drop off point", "collection point", "resource building",
        "place for food", "place for the food", "place to store food", "place to put food", "place to put the food",
        "somewhere to store food", "somewhere to put the food", "scrap store", "scrap place",
    ]),
    (Role::Rack, &["tech building", "tech lab", "server", "servers", "data center", "tech center"]),
    (Role::Post, &[
        "research building", "lab", "laboratory", "research lab", "workshop", "scratching pole", "science lab",
        "research center", "research centre", "science building", "upgrade building", "library", "university",
        "blacksmith", "armory", "forge", "place to research", "somewhere to research",
    ]),
    (Role::Tower, &[
        "tower", "defense tower", "turret", "guard tower", "cannon", "laser", "defense", "defenses", "defence",
        "watch tower", "lookout tower", "defensive tower", "gun tower", "gun turret", "gun", "sentry gun",
    ]),
    (Role::Supply, &[
        "supply", "supply building", "supply depot", "housing", "houses", "supplies", "more supply", "more room",
        "more beds", "more space", "more housing", "some room", "room for", "house", "bed", "beds", "bedroom",
        "sleeping place", "sleeping quarters", "quarters", "dormitory", "dorm", "nest", "hut", "place to sleep",
        "places to sleep", "somewhere to sleep", "place to live", "place to nap", "place to rest", "place for beds",
    ]),
    (Role::Garrison, &["bunker", "gate", "wall", "walls", "shelter", "door"]),
    (Role::Box, &["box", "main building", "town hall"]),
];

const GOODS: Rows<Goods> = &[
    (Goods::Only(ResourceType::Food), &["food", "snacks", "dinner", "lunch", "meat", "scrap", "scraps", "junk", "metal"]),
    (Goods::Berries, &["berries", "berry", "berry bush", "berry bushes"]),
    (Goods::Fish, &["fishes", "salmon", "tuna"]),
    (Goods::Only(ResourceType::GpuCores), &["gpu", "gpus", "gpu cores", "chips", "computer chips", "cores", "gpu deposit", "graphics cards", "compute"]),
    (Goods::Only(ResourceType::Nft), &["nft", "nfts", "monkey mine"]),
    (Goods::Glitter, &["glitter", "glitter bomb", "glitter bombs", "glitter bag", "glitter bags", "bags", "sacks", "pink bags"]),
    (Goods::Any, &["resources", "resource", "stuff", "money", "materials", "deposit", "gold", "minerals"]),
];

const UPGRADES: Rows<UpgradeCategory> = &[
    (UpgradeCategory::Damage, &["damage", "claws", "teeth", "fangs", "talons", "weapons", "attack damage", "attack power", "sharper claws", "firepower"]),
    (UpgradeCategory::Health, &["health", "armor", "armour", "fur", "thicker fur", "hide", "plumage", "defense upgrade", "hit points", "toughness"]),
    (UpgradeCategory::Speed, &["speed", "paws", "wings", "nimble paws", "movement speed", "movement"]),
];

const PRONOUNS: Rows<Pronoun> = &[
    (Pronoun::Me, &["me", "us", "myself", "i", "we", "my position"]),
    (Pronoun::You, &["you", "yourself", "yourselves", "yourselfs", "u"]),
    (Pronoun::Them, &["them", "they", "em", "all of them", "him", "her", "he", "she", "these", "those", "these guys", "themselves", "every one of them", "each other"]),
    (Pronoun::It, &["it", "this", "that"]),
    (Pronoun::Anyone, &["anyone", "anybody", "someone", "somebody", "any of them", "any of you", "any cat", "any unit", "one of them", "one of you", "any", "a cat", "a unit", "anyone who", "whoever"]),
];

const PREPS: Rows<Prep> = &[
    (Prep::To, &["to", "toward", "towards", "into", "onto", "inside", "up to", "over to", "all the way to", "until you reach"]),
    (Prep::At, &["at", "on", "in", "over", "across", "along", "through", "past", "via", "by way of", "under"]),
    (Prep::Near, &["near", "by", "next to", "beside", "close to", "around", "round", "close by", "in front of", "ahead of", "on our side of", "on this side of", "this side of", "at the side of", "between", "outside", "outside of"]),
    (Prep::Behind, &["behind", "at the back of", "on the other side of", "on the far side of", "the far side of", "beyond"]),
    (Prep::With, &["with", "using", "together with", "along with", "by using"]),
    (Prep::From, &["from", "away from", "out of", "off"]),
    (Prep::For, &["for"]),
    (Prep::Of, &["of"]),
];

const LITTLE: &[(Word, &[&str])] = &[
    (Word::And, &["and", "adn", "nad", "plus", "also", "and also", "while", "as well as", "meanwhile", "n", "whilst"]),
    (Word::Then, &[
        "then", "and then", "after that", "afterwards", "after this", "next", "later", "once there", "when there",
        "when you get there", "when you are there", "when youre there", "once you are there", "once youre there",
        "when done", "when youre done", "once done", "when finished", "when you arrive", "after which", "finally",
        "and once there", "and when there", "and afterwards", "followed by", "when they are dead", "when theyre dead",
        "once they are dead", "once theyre dead",
    ]),
    (Word::Except, &["except", "except for", "but not", "without", "apart from", "other than", "excluding", "minus", "save for", "besides", "and not", "but", "not including"]),
    (Word::Not, &["not", "dont", "never", "do not", "wont", "shouldnt", "no longer", "stop being"]),
    (Word::If, &["if", "when", "whenever", "as soon as", "once", "in case", "any time", "anytime", "the moment", "every time", "should", "after"]),
    (Word::Until, &["until", "till", "unless"]),
    (Word::Always, &["keep", "always", "constantly", "nonstop", "non stop", "forever", "from now on", "all the time", "continue", "keep on", "continuously", "repeatedly", "continue to"]),
    (Word::Mine, &["our", "my", "ours"]),
    (Word::Theirs, &["their", "theirs", "enemys", "his"]),
    (Word::The, &["the", "teh", "hte", "th", "a", "an", "your", "some of the", "every", "each", "our own", "another", "whatever", "which", "its"]),
    (Word::Number(1), &["one of the", "one of", "one of our", "one of my", "one of your"]),
    (Word::Half, &["half", "half of", "half the", "half of the", "50 percent of"]),
    (Word::Few, &["few", "a few", "some", "some of", "several", "a couple", "a couple of", "couple", "couple of", "a bunch of", "a bunch", "bunch of"]),
    (Word::Rest, &["everyone else", "everybody else", "anyone else", "rest", "the rest", "others", "the others", "remaining", "other", "the other", "rest of", "the rest of", "rest of you", "the rest of you", "rest of you guys", "rest of us", "other half", "the other half", "remainder"]),
    (Word::Building(BuildingKind::ThornHedge), &[
        "barricade", "barricades", "barrier", "barriers", "hedge", "hedges", "roadblock", "blockade",
    ]),
    (Word::One, &["ones", "one", "guy", "dude", "fellow", "critter"]),
];

/// Said around an order without changing it.
const FILLERS: &[&str] = &[
    "first", "at first", "first of all", "please", "pls", "plz", "now", "right now", "okay", "ok", "k", "alright", "all right", "hey", "uh", "um", "er",
    "so", "well", "oh", "hmm", "lets", "let us", "just", "quickly", "quick", "immediately", "asap", "again", "everyones", "yet", "for now", "a while", "a bit",
    "can you", "could you", "would you", "will you", "can we", "could we", "i want", "i want you to", "i want to",
    "i need", "i need you to", "we need to", "we need", "we should", "you should", "you must", "you have to", "we have to",
    "we must", "i would like", "id like", "i would like you to", "id like you to", "try to", "try and", "start", "begin",
    "start to", "go and", "go ahead and", "go on and", "and go", "le chat", "lechat", "dear", "hello", "hi", "yo",
    "will", "shall", "must", "are", "is", "am", "be", "was", "were", "been", "being", "to be", "gonna", "going to",
    "at the same time", "same time", "both at once", "all at once", "simultaneously", "in sync",
    "come on", "cmon", "for me", "for us", "really", "very", "maybe", "perhaps", "kindly", "today", "carefully", "peacefully", "quiet",
    "slowly", "fast as you can", "as fast as you can", "as fast as possible", "hard", "all the way", "at once",
    "the hell", "fucking", "damn", "bloody", "goddamn", "asap please", "real", "please please", "yes", "yeah", "yep",
    "sure", "no", "good", "nice", "do", "does", "did", "that are", "who are", "which are", "thats", "that is", "whos",
    "purple", "yellow", "white", "black", "red", "blue", "green", "grey", "gray", "brown", "orange", "pink",
    "or whatever they are", "or whatever", "whatever they are", "whoever they are",
    "out",
    "but keep to the trees", "keep to the trees", "but stay in the trees", "keep to the shadows", "stay out of sight",
    "new", "newest", "to pieces", "to bits", "to shreds",
    "no wait", "wait no", "off we go", "off you go", "here we go",
    "speed up", "wake up", "stand up", "cheer up", "get up", "stay close together", "keep close together",
    "dont just stand there", "do not just stand there", "dont just sit there", "dont stand there", "do something",
    "ignore the small fry", "ignore the small ones", "ignore the others", "ignore the rest", "ignore them", "forget the rest",
    "forget the others", "leave the rest", "leave the others", "leave the small ones", "small fry",
    "who is", "who can still walk", "who can walk", "who can still fight", "who can fight", "who can",
    "who is still standing", "still standing", "still alive", "currently", "left over", "as well", "too", "together", "there is", "there are", "straight away", "way",
    "guys please", "sir", "siege mode", "at ease", "in there", "out there", "up there", "down there", "position there",
    "actually", "instead", "simply", "everywhere", "way over", "anyway", "still", "have to", "has to", "need to",
    "would", "could", "can", "ready", "get ready", "get ready to", "prepare to", "prepare", "be ready to", "area",
    "land", "location", "side", "place there", "part", "region", "direction", "position now", "point", "zone",
    "doing", "feeling", "holding up", "seconds", "second", "secs", "minutes", "minute", "in the direction of", "so that", "more please", "the way", "hurry", "hurry up", "speed up", "wake up",
    "get up", "man up", "faster", "of course", "you know",
];

/// Other words for a number; the plain ones are in [`number_words`].
const NUMBERS: Rows<usize> = &[
    (1, &["1", "a single", "exactly one", "just one", "only one"]),
    (2, &["a pair of", "pair of"]),
    (12, &["a dozen", "dozen"]),
    (24, &["two dozen"]),
    (60, &["a minute"]),
    (100, &["a hundred", "hundred", "one hundred"]),
];

/// "eighteen", "twenty five". One is in [`LITTLE`]: "the big one".
fn number_words(n: usize) -> String {
    const SMALL: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match (n / 10, n % 10) {
        (0 | 1, _) => SMALL[n].into(),
        (tens, 0) => TENS[tens].into(),
        (tens, rest) => format!("{} {}", TENS[tens], SMALL[rest]),
    }
}

/// Everyday words that are no slip of the finger for a word of ours: "love"
/// is not "move". They stay unknown.
pub const EVERYDAY: &[&str] = &[
    "about", "always", "because", "been", "before", "best", "better", "book", "both", "call", "care", "chat",
    "cheese", "clock", "cold", "color", "cool", "could", "dance", "dark", "dear", "deal", "door", "dream", "drink",
    "each", "even", "ever", "every", "face", "fact", "fall", "fate", "feel", "fill", "fine", "fool", "foot", "fork",
    "form", "four", "from", "full", "game", "give", "gone", "good", "half", "hand", "happy", "hate", "have", "hear",
    "hell", "help", "hope", "horse", "hour", "idea", "important", "keep", "kind", "king", "know", "lady", "lake",
    "last", "life", "light", "like", "line", "live", "long", "look", "lose", "lost", "love", "luck", "made", "make",
    "many", "math", "maybe", "mean", "mind", "miss", "moon", "more", "most", "much", "must", "name", "need", "never",
    "nice", "night", "noon", "nothing", "often", "only", "other", "page", "paint", "park", "part", "pizza", "plan",
    "play", "plus", "poor", "real", "room", "rose", "rule", "said", "same", "seem", "self", "show", "sick", "sing",
    "size", "some", "song", "soon", "soul", "soup", "star", "still", "stuff", "such", "sure", "talk", "taste", "than",
    "that", "their", "them", "there", "thing", "think", "this", "time", "tired", "toast", "today", "true", "turn",
    "used", "very", "want", "warm", "wash", "week", "well", "were", "what", "when", "which", "while", "will", "wine",
    "wish", "with", "word", "work", "world", "would", "wrong", "year", "your",
];

/// The six armies of the game.
pub const FACTIONS: [Faction; 6] = [
    Faction::CatGpt,
    Faction::TheClawed,
    Faction::SeekersOfTheDeep,
    Faction::TheMurder,
    Faction::Llama,
    Faction::Croak,
];

/// The jobs buildings do, with the building each army has for it.
pub fn buildings_of(map: &FactionMap) -> [(Role, BuildingKind); 8] {
    [
        (Role::Box, map.hq),
        (Role::Barracks, map.barracks),
        (Role::Refinery, map.resource_depot),
        (Role::Rack, map.tech),
        (Role::Post, map.research),
        (Role::Supply, map.supply),
        (Role::Tower, map.defense_tower),
        (Role::Garrison, map.garrison),
    ]
}

/// What somebody who plays that army calls its houses for short. They come
/// before the words of every army: a nest has beds for crows, and trains mice.
pub const SHORT_HOUSES: Rows<BuildingKind> = &[
    (BuildingKind::LitterBox, &["litter"]),
    (BuildingKind::ServerRack, &["rack"]),
    (BuildingKind::ScratchingPost, &["scratching", "scratch post", "post"]),
    (BuildingKind::CatFlap, &["flap"]),
    (BuildingKind::LaserPointer, &["pointer"]),
    (BuildingKind::NestBox, &["nest", "box", "nesting box"]),
    (BuildingKind::CarrionCache, &["cache", "carrion"]),
    (BuildingKind::AntennaArray, &["antenna", "antennas", "array"]),
    (BuildingKind::ThornHedge, &["thorns"]),
    (BuildingKind::NestingBox, &["nest", "box", "nest box"]),
    (BuildingKind::SeedVault, &["vault", "seed store", "seeds"]),
    (BuildingKind::JunkTransmitter, &["transmitter"]),
    (BuildingKind::WarrenExpansion, &["warren", "expansion", "more burrow"]),
    (BuildingKind::Mousehole, &["mouse hole", "hole", "tunnel"]),
    (BuildingKind::WarHollow, &["hollow"]),
    (BuildingKind::CoreTap, &["tap"]),
    (BuildingKind::ClawMarks, &["marks"]),
    (BuildingKind::DeepWarren, &["warren", "burrow"]),
    (BuildingKind::BulwarkGate, &["bulwark"]),
    (BuildingKind::SlagThrower, &["thrower", "slag"]),
    (BuildingKind::SpawningPools, &["spawning pool", "spawn pool", "pools"]),
    (BuildingKind::FossilStones, &["fossils", "fossil", "stones"]),
    (BuildingKind::ReedBed, &["reeds", "reed"]),
    (BuildingKind::ChopShop, &["shop"]),
    (BuildingKind::ScrapHeap, &["heap"]),
    (BuildingKind::TinkerBench, &["bench", "tinker"]),
    (BuildingKind::TrashPile, &["trash", "pile", "trash heap"]),
    (BuildingKind::DumpsterRelay, &["relay"]),
];

/// A phrase and what it means.
#[derive(Debug, Clone)]
pub struct Row {
    pub phrase: Vec<String>,
    pub word: Word,
}

fn rows_of<T: Clone>(out: &mut Vec<Row>, rows: Rows<T>, word: impl Fn(T) -> Word) {
    for (value, phrases) in rows {
        for phrase in *phrases {
            out.push(Row { phrase: split(phrase), word: word(value.clone()) });
        }
    }
}

pub fn split(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(str::to_string).collect()
}

/// Every row the game knows on any field. The order decides ties.
pub fn static_rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut out = Vec::new();
        for (word, phrases) in LITTLE {
            for phrase in *phrases {
                out.push(Row { phrase: split(phrase), word: word.clone() });
            }
        }
        rows_of(&mut out, HEROES, Word::Hero);
        rows_of(&mut out, PRONOUNS, Word::Pronoun);
        rows_of(&mut out, CROWDS, Word::Crowd);
        for (name, kind) in UNIT_NAMES.iter().filter(|(n, _)| !NOT_TYPED.contains(n)) {
            out.push(Row { phrase: vec![name.to_string()], word: Word::Kind(*kind) });
        }
        rows_of(&mut out, NICKNAMES, Word::Kind);
        for name in ["scouts", "a scout", "scout cat", "scout unit"] {
            out.push(Row { phrase: split(name), word: Word::ScoutKind });
        }
        for faction in FACTIONS {
            for (_, kind) in buildings_of(&faction_map(faction)) {
                let name = kind.display_name().to_lowercase();
                let name = name.trim_start_matches("the ");
                out.push(Row { phrase: split(name), word: Word::Building(kind) });
            }
        }
        rows_of(&mut out, NUMBERS, Word::Number);
        for n in 2..100 {
            out.push(Row { phrase: split(&number_words(n)), word: Word::Number(n) });
        }
        for phrase in FILLERS {
            out.push(Row { phrase: split(phrase), word: Word::Filler });
        }
        rows_of(&mut out, SIDES, |s| Word::Side(s, false));
        rows_of(&mut out, SCREEN_SIDES, |s| Word::Side(s, true));
        rows_of(&mut out, VERBS, Word::Verb);
        rows_of(&mut out, PREPS, Word::Prep);
        rows_of(&mut out, FROM, Word::From);
        rows_of(&mut out, AHEAD, Word::Ahead);
        rows_of(&mut out, PLACES, Word::Place);
        rows_of(&mut out, GOODS, Word::Goods);
        rows_of(&mut out, FOES, Word::Foe);
        rows_of(&mut out, ANIMALS, Word::Animal);
        rows_of(&mut out, QUALITIES, Word::Quality);
        rows_of(&mut out, UPGRADES, Word::Upgrade);
        rows_of(&mut out, HOUSES, Word::House);
        out
    })
}
