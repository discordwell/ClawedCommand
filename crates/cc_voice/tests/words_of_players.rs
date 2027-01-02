//! What players typed and lost games by, because it was refused, misread, or
//! done by halves: six skirmishes, and the first hour of the campaign.

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{BuildingKind, Faction, UnitKind};
use cc_core::coords::GridPos;
use cc_core::hero::HeroId;
use cc_core::map::GameMap;
use cc_voice::words::act::{Deed, Listening, Memory, Outcome, carry_out};
use cc_sim::campaign::air::Chatter;
use cc_voice::words::answer::{self, Moment, Wit};
use cc_voice::words::duties::{Duties, Job};
use cc_voice::words::field::{Field, House, Purse, Unit};
use cc_voice::words::places::{NamedSpot, find_places};
use cc_voice::words::{read, read_heard};
use cc_voice::words::read::{Act, Said};

fn unit(id: u64, kind: UnitKind, x: i32, y: i32) -> Unit {
    Unit {
        id: EntityId(id),
        kind,
        hero: None,
        look: None,
        at: GridPos::new(x, y),
        hp: 100.0,
        max_hp: 100.0,
        seen: true,
        selected: false,
        busy: false,
        fights: false,
        builds: false,
        abilities: Vec::new(),
    }
}

fn house(id: u64, kind: BuildingKind, x: i32, y: i32, mine: bool) -> House {
    House { id: EntityId(id), kind, bars: false, at: GridPos::new(x, y), mine, ready: true, seen: mine, queued: 0 }
}

/// Open ground, raccoons in one corner and crows in the other.
fn raccoons_against_crows() -> Field {
    let mut field = Field::new(GameMap::new(48, 48));
    field.faction = Faction::Llama;
    field.purse = Purse { food: 500, gpu: 100, supply: 10, cap: 20 };
    field.houses = vec![
        house(101, BuildingKind::TheDumpster, 8, 8, true),
        house(102, BuildingKind::ChopShop, 12, 8, true),
        house(201, BuildingKind::TheParliament, 38, 38, false),
    ];
    field.mine = vec![unit(1, UnitKind::Scrounger, 8, 10)];
    field.mine.extend((0..8).map(|i| unit(10 + i, UnitKind::Bandit, 12 + i as i32 % 4, 12 + i as i32 / 4)));
    field.foes = vec![unit(50, UnitKind::MurderScrounger, 36, 38)];
    field.foes[0].seen = false;
    field
}

fn order(text: &str, field: &Field) -> Outcome {
    let Said::Orders(clauses) = read(text, field).said else { panic!("{text:?} is no order") };
    carry_out(&clauses, field, &mut Memory::default(), Listening::Selected)
}

#[test]
fn scroungers_are_made_though_the_enemy_has_scroungers_too() {
    let field = raccoons_against_crows();
    for text in ["keep making scroungers until we have 18", "keep making scroungers until we have eighteen"] {
        let Said::Orders(clauses) = read(text, &field).said else { panic!("{text:?} is no order") };
        let [clause] = &clauses[..] else { panic!("{clauses:?}") };
        let Act::Train { kind, up_to, .. } = &clause.act else { panic!("{clause:?}") };
        assert_eq!((*kind, up_to.map(|u| u.count)), (Some(UnitKind::Scrounger), Some(18)), "{text:?}");
    }
}

#[test]
fn an_attack_is_for_the_army_while_only_a_worker_is_selected() {
    let mut field = raccoons_against_crows();
    field.mine[0].selected = true;
    let out = order("attack their base", &field);
    let sent = out.commands[0].unit_ids().expect("somebody goes");
    assert_eq!(sent.len(), 8);
    assert!(!sent.contains(&EntityId(1)), "the builder went along: {sent:?}");
}

/// Everybody is where they were sent at once.
fn walk(field: &mut Field, commands: &[GameCommand]) {
    for command in commands {
        let GameCommand::Move { unit_ids, target } = command else { continue };
        field.mine.iter_mut().filter(|u| unit_ids.contains(&u.id)).for_each(|u| u.at = *target);
    }
}

#[test]
fn two_sides_wait_for_each_other_and_strike_together() {
    let mut field = raccoons_against_crows();
    let out = order("attack from the north and the south at the same time", &field);
    let mut duties = Duties::default();
    duties.take_in(&out, 0);
    let Some(Job::Strike(strike)) = duties.list().map(|d| d.job.clone()).next() else { panic!("{:?}", out.duties) };
    assert_eq!(strike.groups.iter().map(|g| g.who.len()).collect::<Vec<_>>(), [4, 4]);
    // The first group is at its place; the other has not set out.
    let late = strike.groups[1].who.clone();
    let mut memory = Memory::default();
    let mut waiting = Vec::new();
    for command in &out.commands {
        if command.unit_ids() == Some(&late) { waiting.push(command.clone()) } else { walk(&mut field, &[command.clone()]) }
    }
    for tick in 1..20 {
        for due in duties.step(&field, tick * 3, &mut memory) {
            assert!(due.news.is_none(), "they did not wait: {due:?}");
            walk(&mut field, &due.outcome.commands);
        }
    }
    walk(&mut field, &waiting);
    let mut struck = Vec::new();
    for tick in 20..40 {
        for due in duties.step(&field, tick * 3, &mut memory) {
            walk(&mut field, &due.outcome.commands);
            struck.extend(due.news.map(|news| (news.deed, due.outcome.commands.len())));
        }
    }
    assert_eq!(struck, [(Deed::Charge, 2)]);
    assert!(duties.is_empty());
}

#[test]
fn a_scout_comes_home_and_tells_what_is_there() {
    let mut field = raccoons_against_crows();
    let out = order("send a bandit to scout the enemy base", &field);
    let mut duties = Duties::default();
    duties.take_in(&out, 0);
    walk(&mut field, &out.commands);
    field.foes.extend((0..3).map(|i| unit(60 + i, UnitKind::Rookclaw, 40, 36 + i as i32)));
    field.foes[0].seen = true;
    field.houses[2].seen = true;
    let due = duties.step(&field, 30, &mut Memory::default()).pop().expect("it has seen them");
    assert!(matches!(due.outcome.commands[..], [GameCommand::Move { .. }]), "{due:?}");
    let news = answer::to_news(&due.news.expect("it tells"), Moment::default(), &mut Wit::default()).text;
    for part in ["three rookclaws", "their parliament", "one who carries lunch"] {
        assert!(news.to_lowercase().contains(part), "{news}");
    }
    walk(&mut field, &due.outcome.commands);
    duties.step(&field, 33, &mut Memory::default());
    assert!(duties.is_empty());
}

#[test]
fn a_big_one_without_a_bed_does_not_keep_the_small_ones_waiting() {
    let mut field = raccoons_against_crows();
    field.purse.supply = 19;
    let out = order("keep training titans and bandits", &field);
    let mut duties = Duties::default();
    duties.take_in(&out, 0);
    let trained = (1..20).flat_map(|i| duties.step(&field, i * 3, &mut Memory::default())).any(|due| {
        due.outcome.commands.iter().any(|c| matches!(c, GameCommand::TrainUnit { unit_kind: UnitKind::Bandit, .. }))
    });
    assert!(trained);
}

#[test]
fn no_line_comes_again_before_the_others_were_said() {
    let field = raccoons_against_crows();
    let mut wit = Wit::default();
    let mut said: Vec<String> = Vec::new();
    let now = Moment { chatter: Chatter::All, ..Moment::default() };
    for _ in 0..8 {
        let text = "build a tower";
        let line = answer::to_orders(&order(text, &field), &read(text, &field), &field, now, &mut wit).text;
        assert!(!said.contains(&line), "{line:?} again after {} others", said.len());
        said.push(line);
    }
}

/// 2027-01-01, asked for so: what is said never interrupts play.
#[test]
fn a_short_yes_is_enough_most_of_the_time_and_always_in_a_fight() {
    let field = raccoons_against_crows();
    let text = "build a tower";
    // At which of 40 orders, one every four seconds, somebody jokes.
    let jokes = |fights: bool, chatter: Chatter| -> Vec<u64> {
        let mut wit = Wit::default();
        let joke = |i: &u64| {
            let now = Moment { tick: i * 40, fights, chatter };
            let said = answer::to_orders(&order(text, &field), &read(text, &field), &field, now, &mut wit).text;
            !said.to_lowercase().ends_with("building a tetanus tower.")
        };
        (0..40).filter(joke).collect()
    };
    let some = jokes(false, Chatter::Some);
    assert!((4..=7).contains(&some.len()), "{some:?}");
    assert!(some.windows(2).all(|two| (two[1] - two[0]) * 40 >= 250), "{some:?}");
    assert!(jokes(true, Chatter::Some).is_empty());
    assert!(jokes(false, Chatter::None).is_empty());
}

/// Cats on open ground, with a place the mission has a name for.
fn cats_with(places: &[(&str, i32, i32)]) -> Field {
    let mut field = Field::new(GameMap::new(48, 48));
    field.can_build = false;
    field.mine = (0..4).map(|i| unit(10 + i, UnitKind::Chonk, 20 + i as i32, 20)).collect();
    let named: Vec<NamedSpot> = places
        .iter()
        .map(|(name, x, y)| NamedSpot { name: (*name).into(), also: Vec::new(), at: GridPos::new(*x, *y) })
        .collect();
    field.places = find_places(&field.map, &named);
    field
}

#[test]
fn a_march_without_a_fight_is_no_attack() {
    let mut field = cats_with(&[("the bridge", 30, 20)]);
    field.foes = vec![unit(50, UnitKind::Swarmer, 32, 20)];
    for text in ["run back to the bridge, no fighting", "everybody back over the bridge, quick", "go to the bridge quietly"] {
        let out = order(text, &field);
        assert!(matches!(out.commands[..], [GameCommand::Move { .. }]), "{text:?}: {:?}", out.commands);
        assert!(out.duties.is_empty(), "{text:?}: {:?}", out.duties);
    }
}

#[test]
fn the_right_door_is_the_next_one_on_the_right() {
    let mut field = cats_with(&[
        ("First left door", 10, 30),
        ("First right door", 30, 30),
        ("Second left door", 12, 40),
        ("Second right door", 28, 40),
    ]);
    for (id, x, y) in [(300, 10, 31), (301, 30, 31), (302, 12, 41), (303, 28, 41)] {
        field.houses.push(House { bars: true, seen: true, ..house(id, BuildingKind::BulwarkGate, x, y, false) });
    }
    let struck = |field: &Field, text: &str| match order(text, field).commands[..] {
        [GameCommand::Attack { target, .. }] => target.0,
        ref other => panic!("{text:?}: {other:?}"),
    };
    assert_eq!((struck(&field, "the right door"), struck(&field, "the left door")), (301, 300));
    // That one is broken, and they stand in it.
    field.houses.retain(|h| h.id.0 != 301);
    field.mine.iter_mut().for_each(|u| u.at = GridPos::new(30, 30));
    assert_eq!(struck(&field, "go through the right door"), 303);
}

#[test]
fn whoever_is_left_saves_all_who_lie_there() {
    let mut field = cats_with(&[]);
    for (id, hero, x) in [(1, HeroId::Kelpie, 30), (2, HeroId::Patches, 26)] {
        field.down.push(Unit { hero: Some(hero), ..unit(id, UnitKind::Nuisance, x, 30) });
    }
    let out = order("mech and chonks, save Kelpie and Patches!", &field);
    let [GameCommand::Move { unit_ids, target }] = &out.commands[..] else { panic!("{:?}", out.commands) };
    assert_eq!((unit_ids.len(), *target), (4, GridPos::new(26, 30)));
    assert_eq!(out.duties.len(), 1, "and then to Kelpie");
    let out = order("everyone to Kelpie", &field);
    assert!(matches!(out.commands[..], [GameCommand::Move { target, .. }] if target == GridPos::new(30, 30)), "{:?}", out.commands);
}

#[test]
fn the_others_are_those_without_a_task() {
    let mut field = cats_with(&[("the pond", 10, 10), ("the hill", 30, 30)]);
    field.mine.extend((0..3).map(|i| unit(20 + i, UnitKind::Hisser, 22 + i as i32, 24)));
    let mut memory = Memory::default();
    let mut say = |text: &str| {
        let Said::Orders(clauses) = read(text, &field).said else { panic!("{text:?} is no order") };
        carry_out(&clauses, &field, &mut memory, Listening::Selected)
    };
    say("hissers guard the pond");
    say("two chonks go to the hill");
    let out = say("the others go to the hill");
    let sent = out.commands[0].unit_ids().expect("somebody goes");
    assert!(sent.iter().all(|id| id.0 < 20), "a guard left the pond: {sent:?}");
}

/// "Stop who carries parts" stood in the goal line, and who typed it saw the
/// own army stop.
#[test]
fn to_stop_an_enemy_is_an_attack() {
    let mut field = cats_with(&[]);
    field.mine.push(unit(20, UnitKind::Hisser, 18, 20));
    field.foes = vec![unit(50, UnitKind::Scrounger, 24, 20)];
    for text in [
        "stop the scroungers",
        "chonks and hissers, stop the scroungers that carry parts",
        "stop them from mending it",
        "stop who carries parts",
    ] {
        let out = order(text, &field);
        let hits = |c: &GameCommand| match c {
            GameCommand::Attack { target, .. } => *target == EntityId(50),
            GameCommand::AttackMove { target, .. } => *target == GridPos::new(24, 20),
            _ => false,
        };
        assert!(out.commands.iter().any(hits), "{text:?}: {:?}", out.commands);
    }
    for text in ["stop", "stop the chonks", "hissers stop", "everybody stop"] {
        let out = order(text, &field);
        assert!(matches!(out.commands[..], [GameCommand::Stop { .. }]), "{text:?}: {:?}", out.commands);
    }
}

/// "Nuisances, get the crate" was heard as "create", and cost the food for
/// another worker while the enemy took the parcel.
#[test]
fn a_crate_is_a_parcel_and_trains_nobody() {
    let mut field = raccoons_against_crows();
    let text = "bandits, get the crate";
    assert!(matches!(read(text, &field).said, Said::Lost { .. }), "{:?}", read(text, &field).said);
    let parcel = NamedSpot { name: "the parcel".into(), also: vec!["crate".into()], at: GridPos::new(24, 24) };
    field.places = find_places(&field.map, &[parcel]);
    let out = order(text, &field);
    let goes = |c: &GameCommand| match c {
        GameCommand::Move { target, .. } | GameCommand::AttackMove { target, .. } => *target == GridPos::new(24, 24),
        _ => false,
    };
    assert!(out.commands.iter().any(goes), "{:?}", out.commands);
}

/// Regression: with the enemy's barracks not yet seen, "attack the barracks" meant one's own, and the army ran home.
#[test]
fn nobody_attacks_a_house_of_their_own() {
    let mut field = raccoons_against_crows();
    let out = order("everybody attack the barracks", &field);
    assert!(out.commands.is_empty(), "{:?}", out.commands);
    field.houses.push(house(202, BuildingKind::Rookery, 36, 36, false));
    let out = order("everybody attack the barracks", &field);
    let [GameCommand::Attack { target, .. }] = &out.commands[..] else { panic!("{:?}", out.commands) };
    assert_eq!(*target, EntityId(202));
}

/// Regression: spoken, the second half of this was taken for a misheard name and the whole refused. A browser
/// writes no comma, and seldom "hissers".
#[test]
fn some_hold_the_bridge_and_everybody_else_attacks_when_it_is_said_aloud() {
    let mut field = Field::new(GameMap::new(48, 48));
    field.places = find_places(&field.map, &[NamedSpot { name: "Lily Pond".into(), also: vec!["pond".into()], at: GridPos::new(20, 20) }]);
    field.mine = (0..3).map(|i| unit(1 + i, UnitKind::Hisser, 8 + i as i32, 10)).collect();
    field.mine.extend((0..4).map(|i| unit(10 + i, UnitKind::Nuisance, 8 + i as i32, 12)));
    field.foes = vec![unit(50, UnitKind::Swarmer, 30, 30)];
    for heard in [
        "hissers hold the pond, everybody else attack",
        "hissers hold the pond everybody else attack",
        "he says hold the pond everybody else attack",
    ] {
        let Said::Orders(clauses) = read_heard(heard, &field).said else { panic!("{heard:?} is no order") };
        let outcome = carry_out(&clauses, &field, &mut Memory::default(), Listening::All);
        let sent: Vec<usize> = outcome.results.iter().map(|r| r.as_ref().map_or(0, |d| d.who.ids.len())).collect();
        assert_eq!(sent, [3, 4], "{heard:?}");
    }
}
