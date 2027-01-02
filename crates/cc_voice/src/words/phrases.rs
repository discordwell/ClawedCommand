//! Ways of speaking, put the way the tables of [`super::lexicon`] expect them,
//! before a word is looked up: "shut him up" is an attack, "keep Kelpie safe"
//! protects her, and "they are attacking our base" wants it defended.

use super::field::Field;
use super::lexicon::{Crowd, Pronoun, Word, split};
use super::places::{Place, PlaceKind};
use super::read::{Names, best_row, is_somebody};
use crate::intent::unit_name_matches;

pub(super) fn plainly(tokens: &mut Vec<String>, field: &Field, names: &Names) {
    pet_names(tokens, names);
    stop_the_others(tokens, field, names);
    where_they_attack(tokens, field);
    // "One on each of the three empty rocks in the river": on each rock.
    if let Some(each) = tokens.iter().position(|t| t == "each") {
        let small = |t: &&String| {
            ["of", "the", "two", "three", "four", "five", "empty", "free", "other"].contains(&t.as_str()) || t.parse::<usize>().is_ok()
        };
        let what = each + 1 + tokens[each + 1..].iter().take_while(small).count();
        if tokens.get(what).is_some_and(|_| matches!(best_row(&tokens[what..], names), Some((_, Word::Place(_) | Word::OfField(_))))) {
            tokens.drain(each + 1..what);
            if tokens.get(each + 2).is_some_and(|t| t == "in") {
                let end = tokens[each + 2..].iter().position(|t| [".", ","].contains(&&**t)).map_or(tokens.len(), |n| each + 2 + n);
                tokens.drain(each + 2..end);
            }
        }
    }
    // A crate is no "create".
    for i in 0..tokens.len() {
        if ["crate", "package"].contains(&&*tokens[i]) && !matches!(best_row(&tokens[i..], names), Some((_, Word::OfField(_)))) {
            tokens[i] = "parcel".into();
        }
    }
    // Who wants a parcel where none lies wants nobody trained.
    for i in 1..tokens.len() {
        let verb = tokens[..i].iter().rposition(|t| ["get", "grab", "fetch", "pick", "take", "collect", "bring", "open"].contains(&&**t));
        if let Some(verb) = verb.filter(|v| i - v <= 3)
            && tokens[i] == "parcel"
            && !matches!(best_row(&tokens[i..], names), Some((_, Word::OfField(_))))
        {
            tokens.splice(verb..i, ["go", "to", "the"].map(String::from));
            break;
        }
    }
    // Who wants to talk to somebody has to walk there.
    for i in 1..tokens.len() {
        if matches!((&*tokens[i - 1], &*tokens[i]), ("talk" | "speak" | "chat", "to" | "with")) {
            (tokens[i - 1], tokens[i]) = ("go".into(), "to".into());
        }
    }
    // "Shut him up before he screams"
    for i in 2..tokens.len() {
        if tokens[i - 2] == "shut" && tokens[i] == "up" {
            (tokens[i - 2], tokens[i]) = ("attack".into(), "please".into());
        }
    }
    // "Somebody fetch Kelpie!", who lies there.
    for i in 1..tokens.len() {
        if ["fetch", "get", "grab", "carry", "bring", "save", "reach"].contains(&&*tokens[i - 1])
            && let Some((_, Word::Hero(h))) = best_row(&tokens[i..], names)
            && field.down.iter().any(|u| u.goes_by(h))
        {
            tokens[i - 1] = "help".into();
        }
    }
    // "Scout with a nuisance" is one of them, not all there are.
    for i in 1..tokens.len() {
        if ["a", "an"].contains(&&*tokens[i - 1])
            && (i == 1 || ["with", "send", "let", "have", "use", "bring", "order"].contains(&&*tokens[i - 2]))
            && !tokens[i].ends_with('s')
            && matches!(best_row(&tokens[i..], names), Some((_, Word::Kind(_) | Word::Crowd(Crowd::Workers))))
        {
            tokens[i - 1] = "one".into();
        }
    }
    // "Keep making scroungers" trains them, whoever has some too. But "make the
    // hissers attack" does not.
    let mut for_me = Vec::new();
    for i in 0..tokens.len() {
        let more = |t: &&String| ["a", "an", "some", "more", "another", "us", "me"].contains(&&***t);
        let counted = |at: usize| match best_row(&tokens[at..], names) {
            Some((n, Word::Number(_) | Word::Few | Word::One)) => at + n,
            _ if tokens[at].parse::<usize>().is_ok() => at + 1,
            _ => at,
        };
        if !["make", "making"].contains(&&*tokens[i]) || i + 1 == tokens.len() {
            continue;
        }
        let at = i;
        let first = i + 1 + tokens[i + 1..].iter().take_while(more).count();
        let after = if first < tokens.len() { counted(first) } else { first };
        let who = after + tokens[after.min(tokens.len())..].iter().take_while(more).count();
        let somebody = |w: &Word| matches!(w, Word::Kind(_) | Word::ScoutKind | Word::Crowd(Crowd::Workers | Crowd::Fighters));
        let Some((_, word)) = tokens.get(who).and_then(|_| best_row(&tokens[who..], names)) else { continue };
        let end = tokens[who..].iter().position(|t| t == ".").map_or(tokens.len(), |n| who + n);
        let orders = || (who + 1..end).any(|at| matches!(best_row(&tokens[at..], names), Some((_, Word::Verb(_) | Word::Crowd(Crowd::Group)))));
        if somebody(&word) && (tokens[at] == "making" || who > at + 1 || !orders()) {
            tokens[at] = "train".into();
            for_me.push(at + 1);
        }
    }
    // "Train me six": for me goes without saying.
    for at in for_me.into_iter().rev() {
        if tokens.get(at).is_some_and(|t| t == "me" || t == "us") {
            tokens.remove(at);
        }
    }
    turns(tokens, names);
    // "One group from the north, another group from the south": half and half.
    let groups: Vec<usize> = (1..tokens.len())
        .filter(|i| ["group", "team", "squad"].contains(&&*tokens[*i]))
        .filter(|i| ["one", "a", "another", "other", "second", "first"].contains(&&*tokens[*i - 1]))
        .collect();
    if let [first, second] = groups[..] {
        (tokens[first - 1], tokens[first]) = ("half".into(), "please".into());
        (tokens[second - 1], tokens[second]) = ("other".into(), "half".into());
    }
    // "No more nuisances": stop training them.
    for i in 2..tokens.len() {
        if tokens[i - 2] == "no"
            && tokens[i - 1] == "more"
            && matches!(best_row(&tokens[i..], names), Some((_, Word::Kind(_) | Word::Crowd(Crowd::Workers))))
        {
            (tokens[i - 2], tokens[i - 1]) = ("stop".into(), "training".into());
        }
    }
    // "Enough workers!" is no word against those who are there.
    if tokens.len() > 1
        && tokens[0] == "enough"
        && matches!(best_row(&tokens[1..], names), Some((_, Word::Kind(_) | Word::Crowd(Crowd::Workers))))
    {
        tokens.splice(..1, ["stop".to_string(), "training".to_string()]);
    }
    // "Only hissers from now on": train them.
    for i in 0..tokens.len() {
        if tokens[i] == "only"
            && let Some((n, Word::Kind(_) | Word::Crowd(Crowd::Workers))) =
                tokens.get(i + 1).and_then(|_| best_row(&tokens[i + 1..], names))
            && tokens[i + 1 + n..].starts_with(&["from", "now", "on"].map(String::from))
        {
            tokens[i] = "train".into();
        }
    }
    // "Keep training hissers until I say stop" is no stop.
    for end in [&["until", "i", "say", "stop"][..], &["until", "i", "say", "so"], &["until", "i", "tell", "you"], &["till", "i", "say", "stop"], &["till", "i", "say", "so"]] {
        while let Some(at) = tokens.windows(end.len()).position(|w| w.iter().zip(end).all(|(a, b)| a == b)) {
            tokens.splice(at..at + end.len(), ["nonstop".to_string()]);
            if tokens.get(at + 1).is_some_and(|t| t == "to" || t == "otherwise") {
                tokens.remove(at + 1);
            }
        }
    }
    // "Fetch fish", "two on the fish": here it is what they bring, and not what they do.
    for i in 1..tokens.len() {
        if tokens[i] == "fish" && ["fetch", "gather", "get", "catch", "bring", "grab", "collect", "some", "more", "the", "on"].contains(&&*tokens[i - 1]) {
            tokens[i] = "fishes".into();
        }
    }
    // "Get more food": who gets it fetches it. What it is, the next word says.
    for i in 0..tokens.len() {
        let between = |t: &&String| ["some", "more", "the", "us", "me", "any"].contains(&t.as_str());
        let next = i + 1 + tokens[i + 1..].iter().take_while(between).count();
        let goods = tokens.get(next).and_then(|_| best_row(&tokens[next..], names));
        if ["get", "bring", "catch", "grab"].contains(&&*tokens[i]) && matches!(goods, Some((_, Word::Goods(_)))) {
            tokens[i] = "fetch".into();
            if tokens.get(i + 1).is_some_and(|t| t == "me" || t == "us") {
                tokens[i + 1] = "please".into();
            }
        }
    }
    // "Pick her up", "help Patches up" and "stand by Patches".
    for i in 2..tokens.len() {
        if tokens[i] == "up" && ["pick", "help", "get", "lift", "wake"].contains(&&*tokens[i - 2]) {
            (tokens[i - 2], tokens[i]) = ("help".into(), "please".into());
        }
        let who = best_row(&tokens[i..], names).map(|(_, w)| w);
        if tokens[i - 2] == "pick" && tokens[i - 1] == "up" && matches!(who, Some(Word::Hero(_) | Word::Pronoun(Pronoun::Them))) {
            (tokens[i - 2], tokens[i - 1]) = ("help".into(), "please".into());
        }
        if tokens[i - 2] == "stand"
            && tokens[i - 1] == "by"
            && matches!(who, Some(Word::Hero(_) | Word::Kind(_) | Word::Pronoun(_) | Word::Animal(_)))
        {
            (tokens[i - 2], tokens[i - 1]) = ("help".into(), "please".into());
        }
    }
}

/// "Defend the yard that is under attack", "go where they attack": the place
/// next to them.
fn where_they_attack(tokens: &mut Vec<String>, field: &Field) {
    const WHERE: &[&str] = &[
        "where they attack", "wherever they attack", "where they are attacking", "wherever they are attacking", "where they come",
        "wherever they come", "where the fight is", "where the fighting is", "where it burns", "where the trouble is",
        "wherever there is trouble",
    ];
    const WHICH: &[&str] = &[
        "that is under attack", "thats under attack", "which is under attack", "under attack", "that is being attacked",
        "thats being attacked", "being attacked", "that they attack", "they attack", "that they are attacking", "they are attacking",
        "that needs help",
    ];
    let find = |lists: &[&str]| {
        let phrases = lists.iter().map(|p| split(p));
        phrases.filter_map(|p| Some((tokens.windows(p.len()).position(|w| w == p)?, p.len()))).min_by_key(|(at, n)| (*at, usize::MAX - n))
    };
    let (from, end, whole) = match (find(WHERE), find(WHICH)) {
        (Some((at, n)), _) if at > 0 => (at, at + n, true),
        // "The yard", and not "if they attack".
        (_, Some((at, n))) if at > 2 && ["the", "that", "a", "any", "whichever"].contains(&&*tokens[at - 2]) => (at - 2, at + n, false),
        _ => return,
    };
    let named = field.places.iter().filter(|p| p.kind == PlaceKind::Named);
    let foes: Vec<_> = field.seen_foes().map(|u| u.at).collect();
    let far = |p: &Place| foes.iter().map(|at| (at.x - p.center.x).abs().max((at.y - p.center.y).abs())).min().unwrap_or(i32::MAX);
    let next = named.min_by_key(|p| far(p)).filter(|p| far(p) <= NEXT_TO);
    match next.and_then(|p| p.called.first()) {
        Some(name) => drop(tokens.splice(from..end, split(name))),
        None if whole => drop(tokens.splice(from..end, split("the enemy"))),
        None => drop(tokens.drain(from + 2..end)),
    }
}

/// Who is this near to a place, in tiles, attacks it.
const NEXT_TO: i32 = 12;

/// "Stop the scroungers that carry parts", "stop them from mending it", "stop
/// who carries parts": when none of ours goes by that name, the enemy is meant.
fn stop_the_others(tokens: &mut Vec<String>, field: &Field, names: &Names) {
    let Some(stop) = tokens.iter().position(|t| t == "stop") else { return };
    let end = tokens[stop..].iter().position(|t| [".", ","].contains(&&**t)).map_or(tokens.len(), |n| stop + n);
    let small = |t: &&String| ["the", "that", "those", "these", "their", "his", "her", "all", "any"].contains(&t.as_str());
    let who = stop + 1 + tokens[stop + 1..end].iter().take_while(small).count();
    let Some(word) = tokens[who..end].first().cloned() else { return };
    let ours = |kind| field.mine.iter().any(|u| u.hero.is_none() && unit_name_matches(kind, u.kind));
    let (last, them) = match best_row(&tokens[who..end], names) {
        _ if ["who", "whoever", "anyone", "anybody", "everyone"].contains(&&*word)
            && tokens[who..end].iter().any(|t| ["carry", "carries", "carrying", "bring", "brings", "bringing"].contains(&&**t)) =>
        {
            (end, "their workers")
        }
        Some((n, Word::Kind(kind))) if !ours(kind) => (who + n, ""),
        // With nobody in sight "stop them" are ours.
        Some((n, Word::Pronoun(Pronoun::Them))) if field.seen_foes().next().is_some() => (who + n, ""),
        _ => return,
    };
    // What they do, or whose they are, is told after it.
    let more = ["that", "who", "which", "from", "with", "carrying", "bringing", "before"];
    if last == end || more.contains(&&*tokens[last]) {
        tokens.drain(last..end);
        if !them.is_empty() {
            tokens.splice(stop + 1.., split(them));
        }
        tokens[stop] = "attack".into();
    }
}

/// Ways of speaking that are said otherwise elsewhere.
/// "My beautiful murder kittens, attack their base": what they are called costs
/// nobody an order. Whoever is named among it is told ("my brave hissers, hold").
fn pet_names(tokens: &mut Vec<String>, names: &Names) {
    let calls = tokens.first().is_some_and(|t| ["my", "you", "oh", "o", "dear", "sweet", "dearest", "come"].contains(&&**t));
    let Some(comma) = tokens.iter().position(|t| t == ",").filter(|_| calls) else { return };
    let word = |at: usize| best_row(&tokens[at..], names).map(|(_, w)| w);
    let orders = (comma + 1..tokens.len()).any(|i| matches!(word(i), Some(Word::Verb(_))));
    // "You lazy furballs" are cats, and no trick.
    let pet = |at: usize| word(at).is_none_or(|w| names.is_trick(&w));
    if !orders || !(0..comma).any(pet) {
        return;
    }
    let named = (0..comma).any(|i| matches!(word(i), Some(Word::Kind(_) | Word::Hero(_))));
    let plain: Vec<bool> = (0..comma).map(|i| !pet(i)).collect();
    if named {
        let mut i = 0;
        tokens.retain(|_| {
            i += 1;
            plain.get(i - 1).copied().unwrap_or(true)
        });
    } else {
        tokens.drain(..=comma);
    }
}

fn turns(tokens: &mut Vec<String>, names: &Names) {
    let is = |t: Option<&String>, list: &[&str]| t.is_some_and(|t| list.contains(&t.as_str()));
    let words = |text: &str| -> Vec<String> { split(text) };
    // "How about attacking them?", "why don't we attack?"
    for lead in ["how about", "what about", "what if we", "what if you", "why dont we", "why dont you", "why not"] {
        if tokens.starts_with(&words(lead)) && tokens.len() > split(lead).len() {
            tokens.drain(..split(lead).len());
        }
    }
    for i in 0..tokens.len() {
        // "Something big" is a big one.
        let quality = |at: usize| match tokens.get(at).and_then(|_| best_row(&tokens[at..], names)) {
            Some((n, Word::Quality(_))) => Some(n),
            _ => None,
        };
        if ["something", "someone", "somebody"].contains(&&*tokens[i])
            && let Some(n) = quality(i + 1)
        {
            tokens.remove(i);
            tokens.insert(i + n, "one".into());
            break;
        }
        // "Get me some big guys" are to be trained, and "get me some food" is not.
        if tokens[i] == "get" && is(tokens.get(i + 1), &["me", "us"]) {
            let counts = |t: &&String| ["some", "a", "an", "more", "another", "few"].contains(&t.as_str()) || t.parse::<usize>().is_ok();
            let who = i + 2 + tokens[i + 2..].iter().take_while(counts).count();
            let word = tokens.get(who).and_then(|_| best_row(&tokens[who..], names)).map(|(_, word)| word);
            if matches!(word, Some(Word::Kind(_) | Word::Quality(_) | Word::Number(_) | Word::Crowd(Crowd::Fighters | Crowd::Workers | Crowd::Everyone))) {
                tokens.splice(i..i + 2, words("train"));
                break;
            }
        }
    }
    // "They are attacking our base!"
    for lead in ["they are attacking", "theyre attacking", "the enemy is attacking", "enemies are attacking"] {
        if tokens.starts_with(&words(lead)) && tokens.len() > split(lead).len() + 1 {
            tokens.splice(..split(lead).len(), words("defend"));
        }
    }
    // "Run back to the bridge, no fighting": go, and that is all.
    for quiet in ["and no fighting", "no fighting", "and dont fight", "dont fight", "without fighting", "without a fight", "no fights", "dont stop to fight", "without attacking", "no attacking", "no biting", "avoid fights", "dont attack anyone", "dont attack anybody"] {
        let quiet = words(quiet);
        if let Some(at) = tokens.windows(quiet.len()).position(|w| w == &quiet[..])
            && at > 0
            && tokens.len() > quiet.len() + 1
        {
            let from = at - usize::from([",", ".", "but"].contains(&&*tokens[at - 1]));
            tokens.splice(from..at + quiet.len(), words("quietly"));
        }
    }
    if tokens.iter().filter(|t| *t != ".").eq(["all", "in"]) {
        *tokens = words("everyone attack");
    }
    for i in 0..tokens.len() {
        // "Keep Kelpie safe", "get Kelpie out of there"
        let end = (i + 2..(i + 5).min(tokens.len())).find(|end| ["safe", "alive", "out"].contains(&&*tokens[*end]));
        let who = |end: usize| tokens[i + 1..end].iter().all(|t| is_somebody(t) || ["the", "and", "our", "my", "them"].contains(&&**t));
        match (&*tokens[i], end.filter(|end| who(*end))) {
            ("keep", Some(end)) if tokens[end] != "out" => {
                tokens[i] = "protect".into();
                tokens.remove(end);
                break;
            }
            ("get" | "pull" | "bring", Some(end)) if tokens[end] == "out" => {
                let told = tokens[i + 1..end].to_vec();
                let rest = tokens[end + 1..].iter().take_while(|t| ["of", "there", "here", "now"].contains(&&***t)).count();
                tokens.splice(i..end + 1 + rest, told.into_iter().chain(["retreat".to_string()]));
                break;
            }
            _ => {}
        }
        // "Better armor", "sharper claws": an upgrade.
        if ["better", "stronger", "thicker", "sharper", "harder"].contains(&&*tokens[i])
            && tokens.get(i + 1).is_some_and(|_| matches!(best_row(&tokens[i + 1..], names), Some((_, Word::Upgrade(_)))))
            && !matches!(best_row(&tokens[i..], names), Some((2.., _)))
        {
            tokens[i] = "upgrade".into();
            break;
        }
        // "Ignore the base, kill their army"
        if tokens[i] == "ignore"
            && let Some(end) = tokens[i..].iter().position(|t| [",", ".", "and"].contains(&t.as_str()))
            && i + end + 1 < tokens.len()
            && !matches!(best_row(&tokens[i..], names), Some((2.., Word::Filler)))
        {
            tokens.drain(i..=i + end);
            break;
        }
        // "Defend against the attack"
        if ["defend", "protect", "guard", "hold"].contains(&&*tokens[i]) && is(tokens.get(i + 1), &["against"]) {
            tokens.truncate(i + 1);
            break;
        }
        // "Scare them away"
        if ["scare", "chase", "drive", "push", "throw", "kick", "frighten"].contains(&&*tokens[i])
            && is(tokens.get(i + 1), &["them", "him", "those", "it"])
            && is(tokens.get(i + 2), &["away", "off", "back", "out"])
        {
            tokens.splice(i..i + 3, words("attack them"));
            break;
        }
    }
    // "Everybody at one target", as the game itself advises.
    if let Some(at) = tokens.windows(2).position(|w| matches!((&*w[0], &*w[1]), ("one" | "same" | "single", "target" | "enemy") | ("same", "one"))) {
        let lead = ["on", "at", "the", "a", "focus", "attack", "shoot", "hit", "all", "pick"];
        let from = at - tokens[..at].iter().rev().take_while(|t| lead.contains(&t.as_str())).count();
        tokens.splice(from..at + 2, words("attack the nearest one"));
    }
    // "Everyone rest": nobody else is meant by "the rest".
    let plain: Vec<&String> = tokens.iter().filter(|t| ![".", ",", "lets", "please", "now", "here", "a", "bit", "while", "up", "let", "take"].contains(&t.as_str())).collect();
    if let [.., rest] = &plain[..]
        && *rest == "rest"
        && plain.len() < 4
        && plain[..plain.len() - 1].iter().all(|t| is_somebody(t) || *t == "the")
        && !tokens.iter().any(|t| t == "the")
    {
        let told: Vec<String> = plain[..plain.len() - 1].iter().map(|t| (*t).clone()).collect();
        *tokens = told.into_iter().chain(words("have a rest")).collect();
    }
    // "Go see what they are doing", "find out what the enemy has": a look at them.
    if let Some(what) = tokens.iter().position(|t| t == "what")
        && what > 0
        && is(tokens.get(what - 1), &["see", "look", "out", "check", "at", "watch", "learn", "report"])
        && (is(tokens.get(what + 1), &["they", "theyre", "theyve"]) || is(tokens.get(what + 2), &["enemy", "other", "badgers", "crows", "mice", "frogs", "cats", "raccoons"]))
    {
        let verbs = ["see", "look", "out", "check", "at", "watch", "learn", "report", "find", "go", "and", "to", "take", "have", "a"];
        let from = what - tokens[..what].iter().rev().take_while(|t| verbs.contains(&t.as_str())).count();
        let end = tokens[what..].iter().position(|t| t == "." || t == ",").map_or(tokens.len(), |n| what + n);
        tokens.splice(from..end, words("scout their base"));
    }
    // "New units go to the ford", "send new fighters to the front": where they meet.
    let recruits = ["unit", "units", "fighter", "fighters", "ones", "recruits", "troops", "soldiers", "guys", "arrivals", "cats"];
    if let Some(new) = (1..tokens.len()).find(|i| tokens[i - 1] == "new" && is(tokens.get(*i), &recruits)) {
        let lead = ["send", "tell", "all", "the", "let", "have", "every"];
        let from = new - 1 - tokens[..new - 1].iter().rev().take_while(|t| lead.contains(&t.as_str())).count();
        let go = ["should", "must", "to", "go", "goes", "gather", "come", "comes", "meet", "wait", "walk", "move", "rally", "stand", "directly", "straight"];
        let steps = tokens[new + 1..].iter().take_while(|t| go.contains(&t.as_str())).count();
        // "New units, please" are wanted, and "train new units" too.
        if steps > 0 && from == 0 && new + 1 + steps < tokens.len() {
            tokens.splice(from..new + 1 + steps, words("rally to"));
        }
    }
    // "The second pond", "another pond": not the one where they are already.
    for i in 0..tokens.len().saturating_sub(1) {
        let place = |at: usize| matches!(best_row(&tokens[at..], names), Some((_, Word::Place(_))));
        if ["other", "second", "next", "new", "another", "2nd"].contains(&&*tokens[i]) && place(i + 1) {
            let known = best_row(&tokens[i..], names).is_some_and(|(n, _)| n > 1);
            if !known {
                tokens.splice(i..=i, words("second nearest"));
                break;
            }
        }
    }
}
