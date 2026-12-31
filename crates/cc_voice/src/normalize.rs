//! Text normalization shared by every voice consumer: the RTS parser in
//! [`crate::intent`] and the scene grammars in [`crate::grammar`].
//!
//! Whisper returns free text ("Hisser's, attack!", "group 1.", "fall back").
//! [`tokenize`] turns it into lowercase word tokens with number words as
//! digits, and the matching helpers compare a spoken token with a vocabulary
//! word through plural, possessive and verb-form stems, then edit distance.

/// Spoken number words that become digit tokens.
const NUMBER_WORDS: &[(&str, &str)] = &[
    ("zero", "0"),
    ("one", "1"),
    ("two", "2"),
    ("three", "3"),
    ("four", "4"),
    ("five", "5"),
    ("six", "6"),
    ("seven", "7"),
    ("eight", "8"),
    ("nine", "9"),
    ("ten", "10"),
];

/// Words that carry no command meaning on their own: articles, politeness,
/// hesitations, and the generic ways of naming "my units". They never count
/// as an unrecognized unit name.
pub const FILLER_WORDS: &[&str] = &[
    "a", "an", "the", "please", "now", "okay", "ok", "alright", "right", "hey", "uh", "um", "uhh",
    "umm", "er", "so", "then", "and", "to", "of", "on", "at", "in", "into", "up", "it", "them",
    "they", "there", "here", "this", "that", "these", "those", "you", "your", "my", "our", "me",
    "us", "we", "i", "lets", "let", "just", "quick", "quickly", "fast", "go", "get", "guys",
    "units", "unit", "troops", "team", "squad", "cats", "cat", "kitties", "every", "is", "are",
    "be", "will", "would", "can", "could", "should", "do", "for", "with", "from", "toward",
    "towards", "over", "back", "out", "again", "oh", "well", "come",
];

/// True if `word` is a filler word (see [`FILLER_WORDS`]).
pub fn is_filler(word: &str) -> bool {
    FILLER_WORDS.contains(&word)
}

/// Words that turn an order around, as [`tokenize`] spells them ("don't" is
/// "dont"). "No" is not one: it answers a yes-or-no choice.
const NEGATIONS: &[&str] = &[
    "not", "dont", "never", "cant", "cannot", "wont", "didnt", "doesnt", "shouldnt",
];

/// True if `word` negates an order ("don't launch", "not that one").
pub fn is_negation(word: &str) -> bool {
    NEGATIONS.contains(&word)
}

/// Lowercase, strip punctuation and apostrophes, split into words, and turn
/// number words into digits.
///
/// Apostrophes are removed rather than split on, so "hisser's" becomes
/// "hissers" (one token that stems to "hisser"), not "hisser" + "s".
pub fn tokenize(text: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\'' || c == '\u{2019}' {
            continue;
        }
        if c.is_alphanumeric() {
            cleaned.extend(c.to_lowercase());
        } else {
            cleaned.push(' ');
        }
    }
    cleaned
        .split_whitespace()
        .map(|w| {
            NUMBER_WORDS
                .iter()
                .find(|(word, _)| *word == w)
                .map_or_else(|| w.to_string(), |(_, digit)| (*digit).to_string())
        })
        .collect()
}

/// Replace multi-word phrases in a token stream. Each rule maps a phrase (as
/// tokens) to its replacement tokens; the longest rule wins at each position.
pub fn apply_phrases(tokens: &[String], rules: &[(&[&str], &[&str])]) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let best = rules
            .iter()
            .filter(|(pattern, _)| {
                i + pattern.len() <= tokens.len()
                    && pattern.iter().zip(&tokens[i..]).all(|(p, t)| p == t)
            })
            .max_by_key(|(pattern, _)| pattern.len());
        match best {
            Some((pattern, replacement)) => {
                out.extend(replacement.iter().map(|s| s.to_string()));
                i += pattern.len();
            }
            None => {
                out.push(tokens[i].clone());
                i += 1;
            }
        }
    }
    out
}

/// The word itself, then the stems it may have come from: plural, possessive
/// and verb forms ("hissers" -> "hisser", "foxes" -> "fox", "attacking" ->
/// "attack", "retreated" -> "retreat", "moving" -> "move").
pub fn stem_candidates(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    let mut push = |s: String| {
        if s.len() >= 3 && !out.contains(&s) {
            out.push(s);
        }
    };
    if let Some(s) = word.strip_suffix("ies") {
        push(format!("{s}y"));
    }
    if let Some(s) = word.strip_suffix("es") {
        push(s.to_string());
    }
    if let Some(s) = word.strip_suffix('s') {
        push(s.to_string());
    }
    // "trainer" -> "train"; only reached for words that are not keywords.
    if let Some(s) = word.strip_suffix("er") {
        push(s.to_string());
    }
    for suffix in ["ing", "ed"] {
        if let Some(s) = word.strip_suffix(suffix) {
            push(s.to_string());
            push(format!("{s}e"));
            // "stopping" -> "stopp" -> "stop"
            let mut chars = s.chars().rev();
            if let (Some(a), Some(b)) = (chars.next(), chars.next())
                && a == b
            {
                push(s[..s.len() - a.len_utf8()].to_string());
            }
        }
    }
    out
}

/// Edit distance with adjacent transpositions (optimal string alignment).
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[n][m]
}

/// How many edits a vocabulary word of this length tolerates. Short words
/// tolerate none: "hold" and "hole" must stay different words.
pub fn fuzzy_tolerance(target_len: usize) -> usize {
    match target_len {
        0..=4 => 0,
        5..=6 => 1,
        _ => 2,
    }
}

/// How closely a spoken token matches a vocabulary word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchQuality {
    /// Within the edit-distance tolerance.
    Fuzzy,
    /// Equal after stemming ("hissers" vs "hisser").
    Stem,
    /// Identical.
    Exact,
}

/// Compare a spoken token with a vocabulary word.
pub fn match_word(spoken: &str, target: &str) -> Option<MatchQuality> {
    if spoken == target {
        return Some(MatchQuality::Exact);
    }
    let stems = stem_candidates(spoken);
    if stems.iter().any(|s| s == target) {
        return Some(MatchQuality::Stem);
    }
    let tolerance = fuzzy_tolerance(target.chars().count());
    if tolerance == 0 {
        return None;
    }
    stems
        .iter()
        .any(|s| edit_distance(s, target) <= tolerance)
        .then_some(MatchQuality::Fuzzy)
}

/// Compare a spoken token with a name: as [`match_word`], but never more
/// than one edit apart. A name picks who or what an order acts on, so
/// "captain" must not reach "chaplain"; two edits off is a hint, not an order.
pub fn match_name(spoken: &str, target: &str) -> Option<MatchQuality> {
    match match_word(spoken, target)? {
        MatchQuality::Fuzzy => stem_candidates(spoken)
            .iter()
            .any(|s| edit_distance(s, target) <= 1)
            .then_some(MatchQuality::Fuzzy),
        close => Some(close),
    }
}

/// Best fuzzy match of `spoken` among `vocabulary` (smallest edit distance,
/// first entry on ties). Exact and stem matches are the caller's job; this is
/// the last resort for misheard names.
pub fn closest_word<'a, T: Copy>(spoken: &str, vocabulary: &'a [(&'a str, T)]) -> Option<T> {
    let stems = stem_candidates(spoken);
    vocabulary
        .iter()
        .filter_map(|(word, value)| {
            let tolerance = fuzzy_tolerance(word.chars().count());
            if tolerance == 0 {
                return None;
            }
            let distance = stems.iter().map(|s| edit_distance(s, word)).min()?;
            (distance <= tolerance).then_some((distance, *value))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, value)| value)
}

/// How alike a heard token and a phrase word are, from 0 (nothing alike) to
/// 1 (the same word or a stem of it).
pub fn word_likeness(heard: &str, word: &str) -> f32 {
    if match_word(heard, word).is_some_and(|q| q >= MatchQuality::Stem) {
        return 1.0;
    }
    let longest = heard.chars().count().max(word.chars().count()).max(1);
    1.0 - edit_distance(heard, word).min(longest) as f32 / longest as f32
}

/// The non-filler words of `text`, tokenized.
fn content_words(text: &str) -> Vec<String> {
    tokenize(text)
        .into_iter()
        .filter(|t| !is_filler(t))
        .collect()
}

/// How well `phrase` explains words nothing understood, from 0 to 1.
/// Fillers aside, each phrase word is compared with the heard word most like
/// it and each heard word with the phrase word most like it; the score is the
/// average of the two. Only heard words are stemmed: "reader" said is like
/// "read", but "read" said is not "reader".
pub fn phrase_likeness(heard: &str, phrase: &str) -> f32 {
    let (heard, words) = (content_words(heard), content_words(phrase));
    if heard.is_empty() || words.is_empty() {
        return 0.0;
    }
    let best_for = |h: &String| {
        words
            .iter()
            .map(|w| word_likeness(h, w))
            .fold(0.0, f32::max)
    };
    let heard_explained = heard.iter().map(best_for).sum::<f32>() / heard.len() as f32;
    let words_said = words
        .iter()
        .map(|w| {
            heard
                .iter()
                .map(|h| word_likeness(h, w))
                .fold(0.0, f32::max)
        })
        .sum::<f32>()
        / words.len() as f32;
    (heard_explained + words_said) / 2.0
}

/// The candidate phrase that best explains words nothing understood, for a
/// "didn't catch that. Try ..." hint: the best [`phrase_likeness`], if at
/// least one half. Ties go to the earlier phrase. `None` when no phrase is
/// close.
pub fn closest_phrase<'a>(
    heard: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let mut best: Option<(f32, &str)> = None;
    for candidate in candidates {
        let score = phrase_likeness(heard, candidate);
        if score >= 0.5 && best.is_none_or(|(b, _)| score > b) {
            best = Some((score, candidate));
        }
    }
    best.map(|(_, phrase)| phrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_phrase_names_the_command_that_was_nearly_said() {
        let phrases = ["fall back", "hold position", "talk to Rex", "attack"];
        assert_eq!(closest_phrase("Full bag.", phrases), Some("fall back"));
        assert_eq!(closest_phrase("hold posit", phrases), Some("hold position"));
        assert_eq!(closest_phrase("chalk to Rex", phrases), Some("talk to Rex"));
        assert_eq!(closest_phrase("make me a sandwich", phrases), None);
        assert_eq!(closest_phrase("", phrases), None);
        assert_eq!(closest_phrase("the", phrases), None);
    }

    #[test]
    fn tokenize_strips_punctuation_and_apostrophes() {
        assert_eq!(tokenize("Hisser's, ATTACK!"), vec!["hissers", "attack"]);
        assert_eq!(tokenize("  all   attack. "), vec!["all", "attack"]);
        assert_eq!(
            tokenize("mouser\u{2019}s scout west"),
            vec!["mousers", "scout", "west"]
        );
    }

    #[test]
    fn tokenize_turns_number_words_into_digits() {
        assert_eq!(tokenize("group one"), vec!["group", "1"]);
        assert_eq!(tokenize("group 1."), vec!["group", "1"]);
        assert_eq!(tokenize("Set group Two"), vec!["set", "group", "2"]);
    }

    #[test]
    fn apply_phrases_prefers_longest_rule() {
        let rules: &[(&[&str], &[&str])] = &[
            (&["fall", "back"], &["retreat"]),
            (&["hold"], &["hold"]),
            (&["hold", "the", "line"], &["hold"]),
        ];
        let toks = tokenize("fall back and hold the line");
        assert_eq!(apply_phrases(&toks, rules), vec!["retreat", "and", "hold"]);
    }

    #[test]
    fn stems_cover_plurals_possessives_and_verb_forms() {
        assert!(stem_candidates("hissers").contains(&"hisser".to_string()));
        assert!(stem_candidates("foxes").contains(&"fox".to_string()));
        assert!(stem_candidates("attacking").contains(&"attack".to_string()));
        assert!(stem_candidates("moving").contains(&"move".to_string()));
        assert!(stem_candidates("retreated").contains(&"retreat".to_string()));
        assert!(stem_candidates("stopping").contains(&"stop".to_string()));
    }

    #[test]
    fn match_word_grades_exact_stem_fuzzy() {
        assert_eq!(match_word("hisser", "hisser"), Some(MatchQuality::Exact));
        assert_eq!(match_word("hissers", "hisser"), Some(MatchQuality::Stem));
        assert_eq!(match_word("hisers", "hisser"), Some(MatchQuality::Fuzzy));
        assert_eq!(match_word("chunks", "chonk"), Some(MatchQuality::Fuzzy));
        assert_eq!(match_word("hole", "hold"), None);
    }

    #[test]
    fn closest_word_picks_smallest_distance() {
        let vocab = [("catnapper", 1), ("sapper", 2), ("hisser", 3)];
        assert_eq!(closest_word("catnaper", &vocab), Some(1));
        assert_eq!(closest_word("hiser", &vocab), Some(3));
        assert_eq!(closest_word("banana", &vocab), None);
    }

    #[test]
    fn edit_distance_counts_transpositions_once() {
        assert_eq!(edit_distance("hisser", "hisser"), 0);
        assert_eq!(edit_distance("hsiser", "hisser"), 1);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
    }
}
