//! Every Whisper transcript the accuracy benches recorded (`bench/heard.tsv`),
//! parsed the way the game parses it. A misheard name must never become an
//! order for more units than the speaker named, and a parser change must not
//! quietly lose a transcript that used to become the intended command.

use cc_voice::intent::parse_voice_text;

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
