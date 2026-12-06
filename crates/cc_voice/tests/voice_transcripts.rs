//! Every Whisper transcript the accuracy benches recorded (`bench/heard.tsv`),
//! parsed the way the game parses it. A misheard name must never become an
//! order for more units than the speaker named, and a parser change must not
//! quietly lose a transcript that used to become the intended command.

use cc_voice::intent::parse_voice_text;

const HEARD: &str = include_str!("../bench/heard.tsv");

/// How many units a command addresses, from its HUD description: every unit,
/// the army, or fewer (a kind, a group, the workers, a build order).
fn breadth(command: &str) -> u8 {
    if command.starts_with("All units") {
        2
    } else if command.starts_with("Army") {
        1
    } else {
        0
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
