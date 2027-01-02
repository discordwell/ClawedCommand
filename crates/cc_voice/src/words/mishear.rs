//! What a microphone makes of a name, undone. "He says attack" is "hissers
//! attack", "protect kill pie" is "protect Kelpie", "fun" is "run": a
//! recogniser writes words it knows for those it does not. Words are compared
//! by how they sound, with what could have been said on this field: who is
//! here, which places there are, and the plain orders.

use cc_core::building_stats::building_stats;
use cc_sim::ai::fsm::faction_map;

use super::act::{hero_name, plural};
use super::careful::order;
use super::field::Field;
use super::lexicon::buildings_of;
use super::read::{Act, Head, Reading, Said, Who, known, read, tokens};
use super::talk::Talk;
use crate::intent::unit_word;
use crate::normalize::is_negation;

/// What people shout, as a whole or beside a name.
const ORDERS: &[&str] = &[
    "attack", "charge", "run", "hold", "stop", "retreat", "fall back", "come back", "come here", "protect", "kill", "hide",
    "spread out", "flank left", "flank right", "scout ahead", "follow", "guard", "cross the river", "gather food",
    "go to", "take", "everybody", "everybody else", "the big one", "the leader", "kill the big one", "kill them all",
    "kill the leader", "everybody attack", "get them", "go go go", "jump", "dance",
];

/// So different a word may sound, per sound of what is put in its place.
const ALIKE: f32 = 0.32;
/// And no more than this in all, however long it is.
const FAR: f32 = 1.8;
/// "Everybody" is put there only for what is nearly the same: a name gone
/// wrong must not send the whole army.
const NEARLY: f32 = 0.16;
/// Of a word that means something by itself more has to speak for another.
const KNOWN: f32 = 0.12;
/// These do not: a microphone puts them where it heard something short.
const SMALL: &[&str] = &[
    "this", "is", "his", "he", "her", "hers", "she", "it", "its", "that", "these", "was", "there", "theres", "as", "or", "and",
    "the", "a", "an", "at", "by", "in", "if", "i", "says", "said",
];
/// Left over from a name that was only put back in part.
const LEFT_OVER: &[&str] = &["by", "is", "his", "he", "her", "hers", "she", "this", "it", "its", "was", "as", "or", "i", "says", "said", "be", "sir", "of"];
/// Breath before an order, and nobody's name: "the attack", "I attack".
const BREATH: &[&str] = &["i", "the", "an", "a", "at", "in", "if", "and"];
/// What people say to each other is not for the cats.
const CHAT: &[&str] = &[
    "hello", "want", "pizza", "dinner", "thanks", "you", "your", "we", "what", "why", "how", "when", "love", "game", "music", "friend", "funny", "claude", "group", "they",
];
/// What each change costs besides, and what every further word of a whole
/// phrase that fits makes good again.
const CHANGED: f32 = 0.3;
const PHRASE: f32 = 0.25;
/// Nobody of that name is here.
const ABSENT: f32 = 0.5;
/// So many of the likeliest changes are tried together.
const TRIES: usize = 11;

/// One change: these words of the sentence are those.
struct Change<'a> {
    from: usize,
    to: usize,
    said: &'a str,
    cost: f32,
}

/// The sentence that sounds most like what was heard and reads as an order,
/// with its reading.
pub fn mend(heard: &str, field: &Field) -> Option<(String, Reading)> {
    let words = tokens(heard);
    let spoken: Vec<&str> = words.iter().map(String::as_str).filter(|w| *w != "," && *w != ".").collect();
    // "Don't" turns everything round, a speech is no order, and a number belongs to a group.
    let number = |w: &str| w.parse::<u32>().is_ok() || ["two", "three", "four", "five", "six"].contains(&w);
    let not_for_us = |w: &&str| is_negation(w) && *w != "no" || CHAT.contains(w) || number(w);
    if spoken.is_empty() || spoken.len() > 14 || spoken.iter().any(not_for_us) {
        return None;
    }
    let could: Vec<(String, Vec<u8>, f32)> =
        vocabulary(field).into_iter().map(|(said, more)| (sounds(&said), said, more)).map(|(s, w, m)| (w, s, m)).collect();
    let mut changes: Vec<Change> = Vec::new();
    for from in 0..spoken.len() {
        for to in from + 1..=(from + 4).min(spoken.len()) {
            let part = spoken[from..to].join(" ");
            let heard = sounds(&part);
            // "The" alone is no name.
            if to - from == 1 && spoken.len() > 1 && ["one", "the", "a", "an", "and", "to", "or", "at", "in", "by", "it", "if", "as"].contains(&&*part) {
                continue;
            }
            // What is there already needs no change, and no word goes lost beside it.
            let there = |said: &str| said == part || spoken[from..to].contains(&said);
            for (said, want, more) in could.iter().filter(|(said, ..)| !there(said)) {
                let limit = if said.starts_with("every") { NEARLY } else { ALIKE };
                let long = want.len().max(3) as f32;
                // A word that means something, and does not stay.
                let gone = |w: &&&str| !SMALL.contains(w) && known(w) && !said.split(' ').any(|s| s == **w);
                let gone = spoken[from..to].iter().filter(gone).count() as f32 / (to - from) as f32;
                let off = unlike(&heard, want) + KNOWN * gone * long;
                if off <= (limit * long).min(FAR) {
                    let phrase = PHRASE * said.matches(' ').count() as f32;
                    changes.push(Change { from, to, said, cost: off + more + CHANGED - phrase });
                }
            }
        }
    }
    if spoken.len() > 1 && BREATH.contains(&spoken[0]) {
        changes.push(Change { from: 0, to: 1, said: "", cost: 0.8 });
    }
    changes.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    // Of several words for the same spot the likeliest few.
    let mut best: Vec<Change> = Vec::new();
    for change in changes {
        if best.len() < TRIES && best.iter().filter(|b| b.from < change.to && change.from < b.to).count() < 6 {
            best.push(change);
        }
    }
    let mut sets: Vec<(f32, u32, bool)> = (1u32..1 << best.len())
        .filter(|set| set.count_ones() <= 3)
        .filter_map(|set| {
            let mut chosen: Vec<&Change> = best.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1).map(|(_, c)| c).collect();
            chosen.sort_by_key(|c| c.from);
            let apart = chosen.windows(2).all(|w| w[0].to <= w[1].from);
            let left = |i: usize, w: &str| LEFT_OVER.contains(&w) && !chosen.iter().any(|c| (c.from..c.to).contains(&i));
            let left = spoken.iter().enumerate().filter(|(i, w)| left(*i, w)).count() as f32;
            apart.then(|| (chosen.iter().map(|c| c.cost).sum::<f32>() + 0.6 * left, set, left > 0.0))
        })
        .collect();
    sets.sort_by(|a, b| a.0.total_cmp(&b.0));
    sets.into_iter().take(48).find_map(|(_, set, left)| {
        let mut out: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < spoken.len() {
            match best.iter().enumerate().find(|(n, c)| set >> n & 1 == 1 && c.from == i) {
                Some((_, change)) => {
                    out.extend(Some(change.said).filter(|s| !s.is_empty()));
                    i = change.to;
                }
                None => {
                    out.push(spoken[i]);
                    i += 1;
                }
            }
        }
        let sentence = out.join(" ");
        // A name of which a piece is left was not found: that is no order for everybody.
        let order = order(&sentence, field).filter(|(_, reading)| !left || names_somebody(&reading.said));
        // "Everybody dense"
        order.or_else(|| {
            let reading = read(&sentence, field);
            let fun = matches!(reading.said, Said::Talk(Talk::Dance | Talk::Jump | Talk::GoodKitty | Talk::PlayDead));
            (fun && !reading.loose).then_some((sentence, reading))
        })
    })
}

fn names_somebody(said: &Said) -> bool {
    let Said::Orders(clauses) = said else { return false };
    let named = |who: &Who| who.parts.iter().all(|p| !matches!(p.head, Head::Everyone | Head::Anybody));
    clauses.iter().all(|c| c.who.as_ref().is_some_and(named) || matches!(&c.act, Act::Protect(who) | Act::Follow(who) if named(who)))
}

/// What may have been said here, and how much less likely that is.
fn vocabulary(field: &Field) -> Vec<(String, f32)> {
    let mut out: Vec<(String, f32)> = ORDERS.iter().map(|w| ((*w).to_string(), 0.0)).collect();
    let mut add = |word: String, more: f32| {
        if !out.iter().any(|(w, _)| *w == word) {
            out.push((word, more));
        }
    };
    for unit in &field.mine {
        match unit.hero {
            Some(hero) => add(hero_name(hero).to_lowercase(), 0.0),
            None => {
                add(plural(unit_word(unit.kind)), 0.0);
                add(unit_word(unit.kind).to_string(), 0.2);
            }
        }
    }
    for place in &field.places {
        let name = place.name.to_lowercase();
        add(name.strip_prefix("the ").map_or(name.clone(), str::to_string), 0.0);
    }
    // "No chonks here" is a better answer than everybody charging.
    for (_, house) in buildings_of(&faction_map(field.faction)) {
        for kind in building_stats(house).can_produce {
            add(plural(unit_word(*kind)), ABSENT);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Sounds
// ---------------------------------------------------------------------------

/// Words that are not said as they are written.
const ODD: &[(&str, &str)] = &[
    ("one", "wun"), ("two", "tu"), ("to", "tu"), ("too", "tu"), ("who", "hu"), ("was", "woz"), ("of", "ov"), ("there", "der"),
    ("their", "der"), ("theyre", "der"), ("they", "de"), ("says", "sez"), ("said", "sed"), ("the", "d"), ("a", "e"),
    ("its", "its"), ("bye", "bai"), ("by", "bai"), ("pie", "pai"), ("pi", "pai"), ("my", "mai"), ("i", "ai"), ("people", "pipl"),
    ("come", "kom"), ("some", "som"), ("cross", "kros"), ("guilty", "gilti"), ("juan", "won"), ("warren", "woren"),
];

/// Roughly how a phrase sounds, a letter for each sound. Vowels are a, e, i, o
/// and u; C is "ch", S is "sh", D is "th".
fn sounds(phrase: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for word in phrase.split(' ') {
        let start = out.len();
        if let Some((_, said)) = ODD.iter().find(|(w, _)| *w == word) {
            out.extend(said.bytes());
            continue;
        }
        let w: Vec<u8> = word.bytes().filter(u8::is_ascii_alphanumeric).collect();
        let at = |i: usize| w.get(i).copied().unwrap_or(b' ');
        let vowel = |c: u8| b"aeiou".contains(&c);
        let mut i = 0;
        while i < w.len() {
            let (two, step): (&[u8], usize) = match (at(i), at(i + 1)) {
                (b't', b'c') if at(i + 2) == b'h' => (b"C", 3),
                (b'd', b'g') if at(i + 2) == b'e' => (b"j", 2),
                (b'g', b'e') if at(i + 2) == b' ' => (b"j", 2),
                (b'c', b'h') => (b"C", 2),
                (b's', b'h') => (b"S", 2),
                (b't', b'h') => (b"D", 2),
                (b'p', b'h') => (b"f", 2),
                (b'c', b'k') => (b"k", 2),
                (b'q', b'u') => (b"kw", 2),
                (b'w', b'h') => (b"w", 2),
                (b'g', b'h') => (b"", 2),
                (b'k', b'n') if i == 0 => (b"n", 2),
                (b'w', b'r') if i == 0 => (b"r", 2),
                (b'c', b'e' | b'i' | b'y') => (b"s", 1),
                (b'c', _) => (b"k", 1),
                (b'x', _) => (b"ks", 1),
                (b'e', b'e' | b'a') => (b"i", 2),
                (b'i', b'e') => (b"i", 2),
                (b'o', b'o' | b'u') => (b"u", 2),
                (b'a', b'i' | b'y') | (b'e', b'i' | b'y') => (b"e", 2),
                (b'a', b'u' | b'w') | (b'o', b'a' | b'w') => (b"o", 2),
                (b'y', _) if i > 0 => (b"i", 1),
                // Not heard at the end: "come", "charge".
                (b'e', b' ') if i > 1 && !vowel(at(i - 1)) => (b"", 1),
                (b'e', b's' | b'd') if i > 1 && at(i + 2) == b' ' && !b"sxzt".contains(&at(i - 1)) && !vowel(at(i - 1)) => (b"", 1),
                _ => (&w[i..=i], 1),
            };
            for s in two {
                if out.len() == start || out.last() != Some(s) {
                    out.push(*s);
                }
            }
            i += step;
        }
    }
    out
}

/// What it costs to take one sound for another, 1 for two that have nothing
/// in common.
fn swap(a: u8, b: u8) -> f32 {
    if a == b {
        return 0.0;
    }
    let any = |x: &[u8], y: &[u8]| x.contains(&a) && y.contains(&b) || y.contains(&a) && x.contains(&b);
    let both = |all: &[u8]| all.contains(&a) && all.contains(&b);
    match () {
        () if both(b"ei") || both(b"ou") || both(b"ao") => 0.2,
        () if both(b"aeiou") => 0.35,
        () if both(b"sz") => 0.05,
        () if both(b"td") || both(b"pb") || both(b"kg") || both(b"fv") => 0.15,
        () if both(b"SCj") => 0.3,
        () if any(b"sz", b"SCj") => 0.4,
        () if both(b"mn") => 0.25,
        () if any(b"D", b"tdfvsz") => 0.35,
        () if any(b"w", b"rv") || any(b"b", b"v") => 0.4,
        () if any(b"D", b"h") || both(b"tkp") || both(b"lr") => 0.45,
        () if any(b"y", b"i") => 0.2,
        () if any(b"C", b"kt") => 0.5,
        () if any(b"f", b"r") => 0.8,
        () => 1.0,
    }
}

/// What it costs when a sound is missing or too many.
fn lack(s: u8) -> f32 {
    match s {
        b'h' => 0.3,
        b'r' | b'e' => 0.35,
        b'a' | b'i' | b'o' | b'u' => 0.45,
        b's' | b'z' | b't' | b'd' => 0.55,
        b'l' | b'n' => 0.65,
        _ => 0.85,
    }
}

/// How different two rows of sounds are.
fn unlike(a: &[u8], b: &[u8]) -> f32 {
    let mut above: Vec<f32> = std::iter::once(0.0).chain(b.iter().scan(0.0, |sum, s| { *sum += lack(*s); Some(*sum) })).collect();
    for &x in a {
        let mut row = vec![above[0] + lack(x)];
        for (j, &y) in b.iter().enumerate() {
            row.push((above[j] + swap(x, y)).min(above[j + 1] + lack(x)).min(row[j] + lack(y)));
        }
        above = row;
    }
    above[b.len()]
}
