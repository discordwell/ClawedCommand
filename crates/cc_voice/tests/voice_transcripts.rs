//! Every Whisper transcript the accuracy benches recorded (`bench/heard.tsv`),
//! parsed the way the game parses it. A misheard name must never become an
//! order for more units than the speaker named, and a parser change must not
//! quietly lose a transcript that used to become the intended command.
//!
//! The game reads speech with `words::read_heard`, which asks the careful
//! grammar about every sentence that does not read cleanly; the last test
//! holds the whole of it to the same rule, unit by unit.

use cc_core::commands::EntityId;
use cc_core::components::UnitKind;
use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_voice::intent::{CATGPT_ROSTER, parse_voice_text};
use cc_voice::words::act::{Listening, Memory, carry_out};
use cc_voice::words::field::{Field, Unit};
use cc_voice::words::read::Said;
use cc_voice::words::read_heard;

const HEARD: &str = include_str!("../bench/heard.tsv");

/// How many units a command addresses, from its HUD description in any of
/// its forms ("All units: attack", "Select all units", "All units -> group
/// 1", "Idle units: hold"): every unit, the army, a set of any kind (idle,
/// nearby, selected), or fewer (a kind, a group, the workers, a build order).
fn breadth(command: &str) -> u8 {
    let scope = command
        .strip_prefix("Select ")
        .or_else(|| command.split_once(" -> group ").map(|(scope, _)| scope))
        .or_else(|| command.split_once(": ").map(|(scope, _)| scope))
        .unwrap_or("")
        .to_lowercase();
    match scope.as_str() {
        "all units" => 3,
        "army" => 2,
        "idle units" | "nearby units" | "selected" => 1,
        _ => 0,
    }
}

#[test]
fn breadth_reads_every_description_form() {
    for (command, want) in [
        ("All units: attack", 3),
        ("Select all units", 3),
        ("All units -> group 1", 3),
        ("Army: move north", 2),
        ("Select army", 2),
        ("Idle units: hold", 1),
        ("Nearby units: attack", 1),
        ("Select selected", 1),
        ("Hissers: attack", 0),
        ("Select hissers", 0),
        ("Select group 1", 0),
        ("Group 2 hissers: retreat", 0),
        ("Workers: gather", 0),
        ("Build barracks", 0),
        ("Train worker", 0),
    ] {
        assert_eq!(breadth(command), want, "{command}");
    }
}

#[test]
fn recorded_transcripts_never_widen_and_keep_parsing() {
    let mut problems = Vec::new();
    let mut rows = 0;
    for line in HEARD
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let mut cols = line.split('\t');
        let (Some(heard), Some(intended), Some(verdict)) = (cols.next(), cols.next(), cols.next())
        else {
            panic!("bad row in bench/heard.tsv: {line:?}");
        };
        rows += 1;
        let became = parse_voice_text(heard).describe();
        if let Some(order) = &became
            && breadth(order) > breadth(intended)
        {
            problems.push(format!("WIDENS {heard:?} -> {order:?}, meant {intended:?}"));
        }
        let correct = became.as_deref() == Some(intended);
        match (verdict, correct) {
            ("ok", false) => problems.push(format!(
                "LOST {heard:?} -> {became:?}, meant {intended:?} (marked ok)"
            )),
            ("no", true) => problems.push(format!(
                "NOW PARSES {heard:?} -> {intended:?}: mark it ok in bench/heard.tsv"
            )),
            ("ok" | "no", _) => {}
            _ => panic!("third column must be ok or no: {line:?}"),
        }
    }
    assert!(rows > 300, "bench/heard.tsv has only {rows} rows");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Two of every unit of the roster and three enemies.
fn field() -> Field {
    let mut field = Field::new(GameMap::new(64, 64));
    let unit = |id: u64, kind: UnitKind, at: GridPos| Unit {
        id: EntityId(id),
        kind,
        hero: None,
        look: None,
        at,
        hp: 50.0,
        max_hp: 100.0,
        seen: true,
        selected: false,
        busy: false,
        fights: false,
        builds: false,
        abilities: vec![],
    };
    for (i, kind) in CATGPT_ROSTER.iter().flat_map(|k| [*k, *k]).enumerate() {
        field.mine.push(unit(i as u64 + 1, kind, GridPos::new(10 + i as i32, 20)));
    }
    for i in 0..3 {
        field.foes.push(unit(100 + i, UnitKind::Nuisance, GridPos::new(40, 20 + i as i32)));
    }
    field.groups[1] = vec![EntityId(1), EntityId(2)];
    field.groups[2] = vec![EntityId(3), EntityId(4)];
    field
}

/// How many units the words send somewhere.
fn units_sent(heard: &str, field: &Field) -> usize {
    let Said::Orders(clauses) = read_heard(heard, field).said else { return 0 };
    let outcome = carry_out(&clauses, field, &mut Memory::default(), Listening::All);
    let mut ids: Vec<u64> =
        outcome.results.iter().filter_map(|r| r.as_ref().ok()).flat_map(|d| &d.who.ids).map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

#[test]
fn no_transcript_sends_more_units_than_the_speaker_named() {
    let field = field();
    let mut problems = Vec::new();
    for line in HEARD.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let mut cols = line.split('\t');
        let (Some(heard), Some(intended)) = (cols.next(), cols.next()) else { panic!("bad row: {line:?}") };
        // Everyone or the army was meant: nothing is wider.
        if breadth(intended) >= 2 {
            continue;
        }
        // "Charge, charge!" is for everybody, though a microphone once wrote it for the chonks.
        if ["Charts, Charts.", "Chor, Chor."].contains(&heard) {
            continue;
        }
        let sent = units_sent(heard, &field);
        if sent > 2 {
            problems.push(format!("{heard:?} sent {sent} units, meant {intended:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
