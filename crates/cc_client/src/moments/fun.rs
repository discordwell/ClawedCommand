//! Which order was the funniest, which picture goes with it, and the few words
//! on the poster. Rules, no model.

use serde::Serialize;

use cc_voice::events::Volume;
use cc_voice::words::lexicon::{self, Word};
use cc_voice::words::talk::{self, Talk};

use super::album::Still;
use super::watch::{Battle, Lost, Order, SECOND, Spoken};

/// What stands on the poster.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Words {
    pub won: bool,
    /// The large sentence, and who said it; nobody when it is a plain fact.
    pub said: String,
    /// "yelled", "whispered", or nothing.
    pub how: &'static str,
    pub by: String,
    pub answer: String,
    pub answered_by: String,
    /// A file in `assets/portraits/` for whoever speaks.
    pub face: String,
    /// What came of it.
    pub after: String,
    /// Against whom, or which mission.
    pub place: String,
    pub time: String,
}

/// How little a word is needed in an order: what every order says counts for
/// nothing, and what the game has never heard of for most.
fn spare(word: &str) -> f32 {
    let row = lexicon::static_rows().iter().find(|row| row.phrase.len() == 1 && row.phrase[0] == word);
    match row.map(|row| &row.word) {
        None | Some(Word::Unknown) => 0.9,
        Some(Word::Filler) => 0.35,
        Some(_) => 0.0,
    }
}

fn words_of(said: &str) -> Vec<String> {
    said.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.replace('\'', ""))
        .filter(|w| !w.is_empty())
        .collect()
}

/// What one says to them for fun, and they do something about it.
fn to_him(talk: Talk) -> bool {
    use Talk::*;
    matches!(talk, Swear | Insult | Love | Pet | Treat | Dance | Jump | GoodKitty | PlayDead | Meow)
}

/// How funny the words themselves are, with what Le Chat made of them.
fn wit(said: &str, answer: &str, understood: bool) -> f32 {
    let letters: Vec<char> = said.chars().filter(|c| c.is_alphabetic()).collect();
    let words = words_of(said);
    let says = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    let mut fun = words.iter().map(|w| spare(w)).sum::<f32>().min(5.0);
    fun += words.len().min(12) as f32 * 0.15;
    fun += said.chars().filter(|c| *c == '!').count().min(3) as f32 * 0.5;
    if letters.len() >= 6 && !letters.iter().any(|c| c.is_lowercase()) {
        fun += 2.0;
    }
    if says(&["please", "pls", "sorry", "thanks"]) {
        fun += 0.8;
    }
    // Swearing, pet names and nonsense; to these he has answers of their own.
    fun += match talk::anywhere(&words) {
        Some(talk) if to_him(talk) => 2.5,
        Some(_) => 1.0,
        None => 0.0,
    };
    // To a word he does not know he always says the same.
    fun += if understood { 1.0 } else if answer.contains('"') { 0.5 } else { 2.0 };
    // Housekeeping and questions about the game.
    if says(&["build", "train", "training", "gather"]) || talk::question(&words).is_some() {
        fun -= 2.0;
    }
    // One word alone has no point, and a long speech is not read.
    if words.len() < 3 {
        fun -= 2.0;
    }
    fun - said.chars().count().saturating_sub(90) as f32 * 0.08
}

/// The same with what came of it: a plan that went wrong is the better joke.
fn fun(order: &Order) -> f32 {
    let lost = order.ours.many.min(12) as f32 * 0.3 + order.theirs.many.min(12) as f32 * 0.12;
    let end = if order.nobody_left || order.house_fell.is_some() { 1.5 } else { 0.0 };
    // A yell is short, and has its point all the same.
    let yelled = if order.volume == Volume::Yelled && words_of(&order.said).len() < 3 { 2.0 } else { 0.0 };
    let misheard = if order.misheard && order.understood { 1.5 } else { 0.0 };
    wit(&order.said, &order.answer, order.understood) + lost + end + yelled + misheard
}

/// Whether it is worth showing: it was carried out, all of it, or what he said
/// instead is the joke. That is so when he was sworn at, loved or offered fish.
/// An order he only failed to understand is none.
fn a_story(order: &Order) -> bool {
    let words = words_of(&order.said);
    let to_him = talk::anywhere(&words).is_some_and(to_him);
    !order.said.is_empty() && (to_him || order.understood && !order.answer.contains("I skipped"))
}

/// The later one of two that are as funny.
pub fn funniest(orders: &[Order]) -> Option<&Order> {
    orders.iter().filter(|o| a_story(o)).max_by(|a, b| fun(a).total_cmp(&fun(b)))
}

/// The best picture; one from just after the order counts for more.
pub fn best_still<'a>(stills: &'a [Still], order: Option<&Order>) -> Option<&'a Still> {
    let worth = |still: &Still| {
        let after = order.is_some_and(|o| (o.tick..o.tick + 40 * SECOND).contains(&still.scene.tick));
        still.scene.worth * if after { 2.0 } else { 1.0 }
    };
    stills.iter().max_by(|a, b| worth(a).total_cmp(&worth(b)))
}

fn count(lost: Lost, else_of: &str) -> String {
    match (lost.many, lost.animal()) {
        (1, Some((one, _))) => format!("1 {one}"),
        (n, Some((_, many))) => format!("{n} {many}"),
        (n, None) => format!("{n} {else_of}"),
    }
}

fn were(n: u32) -> &'static str {
    if n == 1 { "was" } else { "were" }
}

/// `unhurt`: in the whole battle nobody of the player's fell, or was down.
fn what_came_of(order: &Order, unhurt: bool, score: &str) -> String {
    let secs = (order.until - order.tick) / SECOND;
    let (ours, theirs) = (order.ours.many, order.theirs.many);
    let (us, them) = (count(order.ours, "of ours"), count(order.theirs, "of them"));
    let when = if secs < 2 { "One second later".to_string() } else { format!("{secs} seconds later") };
    if let Some(mine) = order.house_fell {
        return format!("{when}, {} house fell.", if mine { "our" } else { "their" });
    }
    match (ours, theirs) {
        (0, 0) if order.understood && unhurt => "Nobody got hurt.".into(),
        (0, 0) if order.understood => format!("In the end: {score}"),
        (0, 0) => "Nothing happened.".into(),
        _ if order.nobody_left => format!("{when}, nobody was left."),
        (o, 0) => format!("{when}, {us} {} gone.", were(o)),
        (0, t) => format!("{when}, {them} {} gone.", were(t)),
        (o, t) if o > t => format!("{when}: {us} gone, {them}."),
        _ => format!("{when}: {them} gone, {us}."),
    }
}

fn fell(n: Lost, whose: &str) -> String {
    format!("{} fell.", capital(&count(n, whose)))
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

/// The answer without the sentences it suggests: those are for the player.
fn without_hint(answer: &str) -> String {
    let hint = ["Try \"", "Like \"", "start with \"", "I'd try \""].iter().filter_map(|h| answer.find(h)).min();
    let end = hint.and_then(|at| answer[..at].rfind(['.', '!', '?']));
    end.map_or(answer, |end| &answer[..=end]).to_string()
}

/// A line of the story that stands on its own: short, with a second thought.
fn best_line(spoken: &[Spoken]) -> Option<&Spoken> {
    let good = |line: &Spoken| {
        let long = line.text.chars().count();
        let sentences = line.text.matches(['.', '!', '?']).count();
        let asks = line.text.contains('?');
        (18..=110).contains(&long)
            .then(|| sentences.min(3) as f32 + if asks { 0.5 } else { 0.0 } - (long as f32 - 60.0).abs() / 40.0)
    };
    // A Claude that commanded has the word.
    let by_claude = |line: &&Spoken| line.speaker == "Claude";
    let commanded = spoken.iter().any(|l| by_claude(&l));
    spoken.iter().filter(|l| !commanded || by_claude(l)).filter_map(|l| Some((good(l)?, l))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, l)| l)
}

/// Said when the battle ended the other way than this order looks.
fn all_the_same(order: &Order, won: bool) -> &'static str {
    let (ours, theirs) = (order.ours.many, order.theirs.many);
    match (won, order.house_fell) {
        (_, Some(mine)) if mine != won => "",
        (true, _) if ours > theirs || order.nobody_left => " We won anyway.",
        (false, _) if theirs > ours => " We lost anyway.",
        (false, _) if ours + theirs == 0 => " Then we lost.",
        _ => "",
    }
}

/// The words without where and when.
pub fn choose(battle: &Battle, stills: &[Still], won: bool) -> Words {
    let (ours, theirs) = (battle.ours, battle.theirs);
    let score = format!("{} {}", fell(theirs, "of them"), fell(ours, "of ours"));
    if let Some(order) = funniest(&battle.orders) {
        let unhurt = ours.many == 0 && !battle.knocked_down;
        return Words {
            said: order.said.clone(),
            how: match order.volume {
                Volume::Yelled => "yelled",
                Volume::Whispered => "whispered",
                Volume::Said => "",
            },
            by: "You".into(),
            answer: without_hint(&order.answer),
            answered_by: if order.to_claude { "Claude" } else { "Le Chat" }.into(),
            after: what_came_of(order, unhurt, &score) + all_the_same(order, won),
            ..Words::default()
        };
    }
    if let Some(line) = best_line(&battle.spoken) {
        return Words { said: line.text.clone(), by: line.speaker.clone(), after: score, ..Words::default() };
    }
    let alone = best_still(stills, None).and_then(|s| s.scene.alone);
    let said = match alone {
        Some((who, many)) => format!("{who}, alone against {many}."),
        None if won => "Nobody said a word. It worked anyway.".into(),
        None => "Nobody said a word. That was the plan.".into(),
    };
    Words { said, after: score, ..Words::default() }
}
