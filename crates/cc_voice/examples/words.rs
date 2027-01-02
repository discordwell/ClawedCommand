//! What plain sentences become on a real mission, without the game.
//!
//! ```sh
//! cargo run -p cc_voice --example words                      # writes docs/design/words.md
//! cargo run -p cc_voice --example words -- "hold the pond"   # tries sentences
//! cargo run -p cc_voice --example words -- --on prologue --heard "now let's attack"
//! cargo run -p cc_voice --example words -- --play            # 40 orders in a row, as a player hears them
//! ```
//!
//! Each block of `examples/words.txt` names a field and lists sentences.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::GameCommand;
use cc_core::components::{
    AbilitySlots, Building, BuildingKind, Dead, Health, Look, Owner, Position, Producer, ProductionQueue,
    ResourceDeposit, ResourceType, UnitKind, UnitType, WaveMember,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::mission::{EnemyWave, MissionDefinition, MissionMap, UnitSpawn, WaveTrigger};
use cc_core::unit_stats::base_stats;
use cc_sim::campaign::mutator_state::ControlRestrictions;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{ControlGroups, MapResource, PlayerResources, SpawnPositions};
use cc_voice::words::act::{Listening, Memory, carry_out};
use cc_voice::words::answer::{self, Moment, Wit};
use cc_voice::words::duties::{Duties, describe};
use cc_voice::words::field::{Field, center, dist};
use cc_voice::words::read::Said;
use cc_voice::words::world::{Eyes, Sight, TrickLines};
use cc_voice::words::{catch, read};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mission = "act1_m3_counter_raid".to_string();
    let mut heard = false;
    let mut said = Vec::new();
    let mut words = args.into_iter();
    while let Some(arg) = words.next() {
        match arg.as_str() {
            "--on" => mission = words.next().expect("--on needs a field"),
            "--heard" => heard = true,
            "--play" => return ["act1_m1_pond_defense", "skirmish"].into_iter().for_each(play),
            _ => said.push(arg),
        }
    }
    if !said.is_empty() {
        let field = field_of(&mission);
        let mut table = Table::new(heard);
        for sentence in &said {
            let row = table.row(sentence, &field);
            println!("{sentence}\n    {}\n    {}\n    {}", row.reading, row.orders, row.answer);
        }
        return;
    }
    let list = include_str!("words.txt");
    let mut out = String::from(
        "# What plain sentences become\n\n\
         Written by `cargo run -p cc_voice --example words`; the sentences are in \
         `crates/cc_voice/examples/words.txt`. No model is involved: the words are looked up in the tables of \
         `crates/cc_voice/src/words/lexicon.rs`. Tiles are `x,y` on the mission's map.\n",
    );
    let (mut rows, mut lost) = (0, 0);
    let mut field = None;
    let mut table = Table::new(false);
    for line in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(head) = line.strip_prefix("# ") {
            let (name, about) = head.split_once(':').unwrap_or((head, ""));
            let heard = name.ends_with(" (heard)");
            let name = name.trim_end_matches(" (heard)");
            let here = field_of(name);
            out += &format!(
                "\n## {name}{}\n\n{}\n\nMine: {}. Theirs in sight: {}; out of sight: {}. Places: {}.\n\n\
                 | You {} | It becomes | Le Chat says |\n|---|---|---|\n",
                if heard { ", heard by a microphone" } else { "" },
                about.trim(),
                answer::count_up(&here.mine.iter().collect::<Vec<_>>()),
                answer::count_up(&here.seen_foes().collect::<Vec<_>>()),
                here.foes.iter().filter(|u| !u.seen).count(),
                here.places.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", "),
                if heard { "say" } else { "type" },
            );
            field = Some(here);
            table = Table::new(heard);
            continue;
        }
        let field = field.as_ref().expect("the list begins with a field");
        let row = table.row(line, field);
        rows += 1;
        lost += usize::from(!row.ok);
        out += &format!("| {line} | {} | {} |\n", row.orders, row.answer);
    }
    out += &format!("\n{rows} sentences, {} of them understood and done or answered.\n", rows - lost);
    let path = format!("{ROOT}/docs/design/words.md");
    std::fs::write(&path, out).expect("docs/design is there");
    println!("{rows} sentences, {lost} without a result -> docs/design/words.md");
}

/// Seconds between two orders of somebody who plays with words.
const BETWEEN: u64 = 8;

/// The first 40 orders of the list for this field, one after the other, with
/// what was answered: how long it is and how long it stands there.
fn play(name: &str) {
    let list = include_str!("words.txt");
    let of_this = list.lines().map(str::trim).skip_while(|l| l.strip_prefix("# ").is_none_or(|l| l.split(':').next() != Some(name)));
    let field = field_of(name);
    let is_order = |l: &&str| matches!(read(l, &field).said, Said::Orders(_));
    let orders: Vec<&str> =
        of_this.skip(1).take_while(|l| !l.starts_with("# ")).filter(|l| !l.is_empty()).filter(is_order).collect();
    let mut table = Table::new(false);
    let (mut letters, mut words, mut secs) = (0, 0, 0.0);
    println!("\n{name}");
    for order in orders.iter().cycle().take(40) {
        let answer = table.row(order, &field).answer;
        let long = answer.chars().count();
        // `reading_time` in the client's command line.
        let stands = 2.0 + 0.05 * long as f32;
        println!("{long:4} {stands:4.1} s  {order}  ->  {answer}");
        (letters, words, secs) = (letters + long, words + answer.split_whitespace().count(), secs + stands);
    }
    println!("an answer: {} letters, {} words, {:.1} s", letters / 40, words / 40, secs / 40.0);
}

struct Row {
    reading: String,
    orders: String,
    answer: String,
    ok: bool,
}

/// One sentence after the other, with what Le Chat remembers in between.
struct Table {
    heard: bool,
    memory: Memory,
    duties: Duties,
    wit: Wit,
    tick: u64,
}

impl Table {
    fn new(heard: bool) -> Self {
        Self { heard, memory: Memory::default(), duties: Duties::default(), wit: Wit::default(), tick: 0 }
    }

    fn row(&mut self, sentence: &str, field: &Field) -> Row {
        let caught = self.heard.then(|| catch(&[sentence.to_string()], field));
        let meant = caught.as_ref().and_then(|c| c.meant.clone()).map_or(String::new(), |m| format!("[{m}] "));
        let reading = caught.map_or_else(|| read(sentence, field), |c| c.reading);
        let listening = if self.heard { Listening::All } else { Listening::Selected };
        self.tick += BETWEEN * 10;
        let now = Moment { tick: self.tick, ..Moment::default() };
        let (orders, answer) = match &reading.said {
            Said::Orders(clauses) => {
                let outcome = carry_out(clauses, field, &mut self.memory, listening);
                self.duties.take_in(&outcome, self.tick);
                let mut orders: Vec<String> = outcome.commands.iter().map(|c| in_words(c, field)).collect();
                orders.extend(outcome.duties.iter().map(|d| format!("*{}*", describe(d, field))).filter(|d| d.len() > 2));
                if orders.is_empty() {
                    orders.push("nothing".into());
                }
                (orders.join("; "), answer::to_orders(&outcome, &reading, field, now, &mut self.wit))
            }
            said => {
                let what = match said {
                    Said::Ask(_) => "a question",
                    Said::Talk(_) => "talk",
                    _ => "nothing",
                };
                (what.into(), answer::to_words(said, sentence, field, &self.duties, now, &mut self.wit))
            }
        };
        Row { reading: format!("{:?} loose={}", reading.said, reading.loose), orders, answer: meant + &answer.text, ok: answer.ok }
    }
}

/// A command in a few words: "hissers x3 attack-move to 30,31".
fn in_words(command: &GameCommand, field: &Field) -> String {
    let who = |ids: &[cc_core::commands::EntityId]| {
        let units: Vec<_> = field.mine.iter().filter(|u| ids.contains(&u.id)).collect();
        answer::count_up(&units)
    };
    let name = |id| {
        let unit = field.unit(id).map(|u| format!("{:?} at {},{}", u.kind, u.at.x, u.at.y).to_lowercase());
        let house = field.houses.iter().find(|h| h.id == id).map(|h| h.kind.display_name().to_string());
        unit.or(house).unwrap_or_else(|| "?".into())
    };
    match command {
        GameCommand::Move { unit_ids, target } => format!("{} move to {},{}", who(unit_ids), target.x, target.y),
        GameCommand::AttackMove { unit_ids, target } => {
            format!("{} attack-move to {},{}", who(unit_ids), target.x, target.y)
        }
        GameCommand::Attack { unit_ids, target } => format!("{} attack the {}", who(unit_ids), name(*target)),
        GameCommand::Stop { unit_ids } => format!("{} stop", who(unit_ids)),
        GameCommand::HoldPosition { unit_ids } => format!("{} hold position", who(unit_ids)),
        GameCommand::Select { unit_ids } => format!("select {}", who(unit_ids)),
        GameCommand::Deselect => "deselect".into(),
        GameCommand::GatherResource { unit_ids, deposit } => {
            let at = field.deposits.iter().find(|d| d.id == *deposit).map(|d| d.at);
            format!("{} gather at {}", who(unit_ids), at.map_or("?".into(), |a| format!("{},{}", a.x, a.y)))
        }
        GameCommand::Build { building_kind, position, .. } => {
            format!("build a {} at {},{}", building_kind.display_name(), position.x, position.y)
        }
        GameCommand::TrainUnit { building, unit_kind } => format!("{} trains a {unit_kind:?}", name(*building)),
        GameCommand::SetControlGroup { group, unit_ids } => format!("{} are group {group}", who(unit_ids)),
        GameCommand::RecallControlGroup { group } => format!("select group {group}"),
        GameCommand::SetRallyPoint { target, .. } => format!("rally point at {},{}", target.x, target.y),
        GameCommand::CancelQueue { .. } => "cancel training".into(),
        GameCommand::Research { upgrade, .. } => format!("research {upgrade:?}"),
        GameCommand::ActivateAbility { unit_id, slot, target } => {
            use cc_core::commands::AbilityTarget as On;
            let on = match target {
                On::SelfCast => String::new(),
                On::Position(at) => format!(" on {},{}", at.x, at.y),
                On::Entity(id) => format!(" on the {}", name(*id)),
            };
            let what = field.unit(*unit_id).and_then(|u| u.abilities.iter().find(|a| a.0 == *slot));
            format!("{} uses {}{on}", name(*unit_id), what.map_or("?".into(), |a| format!("{:?}", a.1)))
        }
        GameCommand::CancelResearch { .. } => "cancel research".into(),
    }
}

// ---------------------------------------------------------------------------
// Fields
// ---------------------------------------------------------------------------

/// A mission as it is shortly after its start, with the first enemies come
/// closer so that some are in sight; or `skirmish`, a base with workers.
fn field_of(name: &str) -> Field {
    if let Some(kin) = name.strip_prefix("skirmish") {
        return skirmish(kin.trim());
    }
    // Everybody who has a trick that is aimed came along.
    let (name, tricks) = name.strip_suffix(" with tricks").map_or((name, false), |n| (n, true));
    let (name, quiet) = name.strip_suffix(" at the start").map_or((name, false), |n| (n, true));
    // "..., Kelpie and Patches down": they lie there.
    let (name, down) = match name.strip_suffix(" down").and_then(|n| n.rsplit_once(", ")) {
        Some((name, who)) => (name, who.to_lowercase()),
        None => (name, String::new()),
    };
    // "prologue, step 5": the fifth thing its guide asks for is next.
    let (name, step) = name.split_once(", step ").map_or((name, 1), |(n, s)| (n, s.parse().expect("a number")));
    let path = format!("{ROOT}/assets/campaign/{name}.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mission: MissionDefinition = ron::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    let map = ground(&mission.map);
    let mut world = world_on(map);
    for hero in &mission.player_setup.heroes {
        let kind = cc_core::hero::hero_data(hero.hero_id).base_kind;
        let unit = spawn(&mut world, kind, hero.position, hero.player_id);
        world.entity_mut(unit).insert(cc_core::components::HeroIdentity {
            hero_id: hero.hero_id,
            mission_critical: hero.mission_critical,
        });
        if down.contains(&cc_core::hero::hero_name(hero.hero_id).to_lowercase()) {
            world.entity_mut(unit).insert(cc_core::components::Downed { help_needed: 20 });
        }
    }
    let dress = |world: &mut World, unit: Entity, look: Option<Look>| {
        if let Some(look) = look {
            world.entity_mut(unit).insert(look);
        }
    };
    // Friends who come later are here already.
    for at in &mission.glitter {
        world.spawn((cc_sim::campaign::thief::Glitter { by: 1 }, Position { world: WorldPos::from_grid(*at) }));
    }
    let waves = || mission.enemy_waves.iter();
    let mine = |u: &&UnitSpawn| u.player_id == 0;
    for unit in &mission.player_setup.units {
        let entity = spawn(&mut world, unit.kind, unit.position, unit.player_id);
        dress(&mut world, entity, unit.look);
    }
    for wave in waves() {
        for unit in wave.units.iter().filter(mine) {
            let entity = spawn(&mut world, unit.kind, unit.position, unit.player_id);
            dress(&mut world, entity, unit.look);
            world.entity_mut(entity).insert(WaveMember { wave_id: wave.wave_id.clone() });
        }
    }
    for house in &mission.player_setup.buildings {
        let entity = self::house(&mut world, house.kind, house.position, house.player_id);
        if house.bars {
            world.entity_mut(entity).insert(cc_sim::campaign::barriers::Bars { door: house.door.clone() });
        }
    }
    let theirs = |w: &&EnemyWave| w.units.iter().any(|u| u.player_id != 0);
    let first = waves()
        .filter(theirs)
        .find(|w| matches!(w.trigger, WaveTrigger::Immediate))
        .or_else(|| waves().find(theirs));
    let us = center(mission.player_setup.units.iter().map(|u| u.position).chain(
        mission.player_setup.heroes.iter().map(|h| h.position),
    ))
    .expect("somebody plays");
    if let Some(wave) = first {
        for (i, unit) in wave.units.iter().enumerate() {
            // Half of them have come to seven tiles from us.
            let near = !quiet && i % 2 == 0;
            let at = if near {
                let far = dist(unit.position, us).max(1.0);
                let step = |a: i32, b: i32| b + ((a - b) as f32 * 7.0 / far) as i32;
                GridPos::new(step(unit.position.x, us.x), step(unit.position.y, us.y) + i as i32 / 2)
            } else {
                unit.position
            };
            let entity = spawn(&mut world, unit.kind, at, unit.player_id);
            dress(&mut world, entity, unit.look.or(wave.look));
            world.entity_mut(entity).insert(WaveMember { wave_id: wave.wave_id.clone() });
        }
    }
    if tricks {
        use UnitKind::*;
        for (i, kind) in [FlyingFox, FlyingFox, Mouser, FerretSapper, MechCommander, Shrieker].into_iter().enumerate() {
            spawn(&mut world, kind, GridPos::new(us.x + i as i32 - 3, us.y + 1), 0);
        }
    }
    // One of ours has been hurt.
    if !quiet {
        let mut mine = world.query::<(&mut Health, &Owner, &UnitType)>();
        if let Some((mut health, ..)) = mine.iter_mut(&mut world).filter(|m| m.1.player_id == 0).last() {
            health.current = health.max / 3;
        }
    }
    let mut campaign = CampaignState::default();
    campaign.load_mission(mission);
    campaign.phase = CampaignPhase::InMission;
    campaign.guide_step = step - 1;
    world.insert_resource(campaign);
    look(&mut world, us)
}

/// `skirmish of crows against raccoons on the ford, one worker selected`; every part may be left out. Without a
/// map's name it is a made one.
fn skirmish(about: &str) -> Field {
    use cc_core::components::Faction;
    use cc_core::map_format::ResourceKind;
    let about = format!(" {about} ");
    let army = |word: &str| {
        let armies = [
            ("cats", Faction::CatGpt),
            ("mice", Faction::TheClawed),
            ("crows", Faction::TheMurder),
            ("badgers", Faction::SeekersOfTheDeep),
            ("raccoons", Faction::Llama),
            ("frogs", Faction::Croak),
        ];
        armies.into_iter().find(|(name, _)| about.contains(&format!(" {word} {name}"))).map(|a| a.1)
    };
    let faction = army("of").unwrap_or(Faction::CatGpt);
    let enemy = army("against").unwrap_or(Faction::TheClawed);
    let drawn = ["ford", "woods", "terraces"].into_iter().find(|map| about.contains(&format!("on the {map}")));
    let (map, homes, deposits) = drawn.map_or_else(made_ground, drawn_ground);
    let mut world = world_on(map);
    for (kind, at) in deposits {
        let what = match kind {
            ResourceKind::GpuDeposit => ResourceType::GpuCores,
            ResourceKind::MonkeyMine => ResourceType::Nft,
            _ => ResourceType::Food,
        };
        let deposit = world.spawn((Position { world: WorldPos::from_grid(at) }, ResourceDeposit { resource_type: what, remaining: 500 })).id();
        if kind == ResourceKind::BerryBush {
            world.entity_mut(deposit).insert(cc_core::components::Berries);
        }
    }
    let home = homes[0];
    for (player, at) in (0..).zip(homes) {
        let kin = if player == 0 { faction } else { enemy };
        let map = cc_sim::ai::fsm::faction_map(kin);
        let roster = cc_voice::scene::faction_roster(kin);
        for (kind, dx) in [(map.hq, 0), (map.barracks, 4), (map.research, -4)] {
            house(&mut world, kind, GridPos::new(at.x + dx, at.y), player);
        }
        for i in 0..4 {
            let worker = spawn(&mut world, map.worker, GridPos::new(at.x + i, at.y + 2), player);
            if player == 0 && i == 0 && about.contains("one worker selected") {
                world.entity_mut(worker).insert(cc_core::components::Selected);
            }
        }
        for i in 0..6 {
            spawn(&mut world, roster[1 + i as usize % 3], GridPos::new(at.x + i, at.y + 4), player);
        }
    }
    let mut purses = PlayerResources::default();
    (purses.players[0].food, purses.players[0].gpu_cores) = (600, 120);
    (purses.players[0].supply, purses.players[0].supply_cap) = (12, 20);
    world.insert_resource(purses);
    look(&mut world, home)
}

type Ground = (GameMap, Vec<GridPos>, Vec<(cc_core::map_format::ResourceKind, GridPos)>);

fn made_ground() -> Ground {
    use cc_core::map_gen::{MapGenParams, MapSize, generate_map};
    let def = generate_map(&MapGenParams { map_size: MapSize::Large, num_players: 2, seed: 42, ..default() });
    let tile = |(x, y): (i32, i32)| GridPos::new(x, y);
    let homes = def.spawn_points.iter().map(|s| tile(s.pos)).collect();
    let deposits = def.resources.iter().map(|r| (r.kind, tile(r.pos))).collect();
    (def.to_game_map(), homes, deposits)
}

/// One of the maps one plays a skirmish on.
fn drawn_ground(name: &str) -> Ground {
    #[derive(serde::Deserialize)]
    struct Drawn {
        map: MissionMap,
        homes: Vec<GridPos>,
        deposits: Vec<(cc_core::map_format::ResourceKind, GridPos)>,
    }
    let path = format!("{ROOT}/assets/skirmish/{name}.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let drawn: Drawn = ron::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    (ground(&drawn.map), drawn.homes, drawn.deposits)
}

fn ground(map: &MissionMap) -> GameMap {
    let MissionMap::Inline { width, height, tiles, elevation } = map else { panic!("the map is not drawn") };
    let mut out = GameMap::new(*width, *height);
    for (i, (terrain, up)) in tiles.iter().zip(elevation).enumerate() {
        let at = GridPos::new(i as i32 % *width as i32, i as i32 / *width as i32);
        let tile = out.get_mut(at).expect("on the map");
        (tile.terrain, tile.elevation) = (*terrain, *up);
    }
    out
}

fn world_on(map: GameMap) -> World {
    let mut world = World::new();
    world.insert_resource(MapResource { map });
    world.init_resource::<ControlGroups>();
    world.init_resource::<PlayerResources>();
    world.init_resource::<SpawnPositions>();
    world.init_resource::<ControlRestrictions>();
    world
}

fn spawn(world: &mut World, kind: UnitKind, at: GridPos, player_id: u8) -> Entity {
    let health = base_stats(kind).health;
    world
        .spawn((
            UnitType { kind },
            Position { world: WorldPos::from_grid(at) },
            Owner { player_id },
            Health { current: health, max: health },
            AbilitySlots::from_abilities(cc_core::abilities::unit_abilities(kind)),
        ))
        .id()
}

fn house(world: &mut World, kind: BuildingKind, at: GridPos, player_id: u8) -> Entity {
    let house = (
        Building { kind },
        Position { world: WorldPos::from_grid(at) },
        Owner { player_id },
        Producer,
        ProductionQueue::default(),
    );
    world.spawn(house).id()
}

/// The field through the eyes of the game: my units see eight tiles.
fn look(world: &mut World, start: GridPos) -> Field {
    let (w, h) = {
        let map = &world.resource::<MapResource>().map;
        (map.width as i32, map.height as i32)
    };
    let mut units = world.query_filtered::<(&Position, &Owner), (With<UnitType>, Without<Dead>)>();
    let mine: Vec<GridPos> =
        units.iter(world).filter(|(_, o)| o.player_id == 0).map(|(p, _)| p.world.to_grid()).collect();
    let visible = (0..w * h).map(|i| mine.iter().any(|m| dist(*m, GridPos::new(i % w, i / w)) <= 8.0)).collect();
    world.insert_resource(Sight { width: w as u32, visible, view: Some(start), pointing: false });
    // The client has them.
    world.insert_resource(TrickLines(|_| Some("(the line on its button)")));
    world.run_system_once(move |eyes: Eyes| eyes.field(true, Some(start))).expect("the field can be read")
}
