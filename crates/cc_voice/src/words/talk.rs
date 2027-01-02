//! What people say that is no order: questions, and plain talk.

use cc_core::abilities::AbilityId;
use cc_core::components::UnitKind;

use super::lexicon::split;
use super::read::{Spot, Target, Who};

#[derive(Debug, Clone, PartialEq)]
pub enum Question {
    /// "What can you do", "help".
    CanDo,
    /// "What can we make": houses and units.
    CanMake,
    CanBuild,
    CanTrain,
    /// "What upgrades are there".
    CanResearch,
    /// "How much is a chonk".
    Costs(About),
    /// "What should I do".
    WhatNow,
    HowMany(About),
    WhereIs(About),
    /// "How is Kelpie", "is anyone hurt".
    HowAre(About),
    /// "What is a chonk".
    WhatIs(About),
    /// "How do I beat the badgers".
    HowToBeat(About),
    /// "How much food do we have".
    Stores,
    WhoAreYou,
    /// "What are you doing": the standing orders.
    WhatDoing,
    /// A question he has no answer to.
    Dunno,
}

/// Whom or what a question speaks of.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct About {
    pub theirs: bool,
    pub who: Option<Who>,
    pub target: Option<Target>,
    pub spot: Option<Spot>,
    /// Every kind that is named, for "a hisser or a chonk?".
    pub kinds: Vec<UnitKind>,
    /// "What does hairball do?"
    pub trick: Option<AbilityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    CanDo,
    CanMake,
    CanBuild,
    CanTrain,
    CanResearch,
    Costs,
    WhatNow,
    HowMany,
    WhereIs,
    HowAre,
    WhatIs,
    HowToBeat,
    Stores,
    WhoAreYou,
    WhatDoing,
    Dunno,
}

impl Topic {
    pub fn about(self, about: About) -> Question {
        match self {
            Topic::CanDo => Question::CanDo,
            Topic::CanMake => Question::CanMake,
            Topic::CanBuild => Question::CanBuild,
            Topic::CanTrain => Question::CanTrain,
            Topic::CanResearch => Question::CanResearch,
            Topic::Costs => Question::Costs(about),
            Topic::WhatNow => Question::WhatNow,
            Topic::HowMany => Question::HowMany(about),
            Topic::WhereIs => Question::WhereIs(about),
            Topic::HowAre => Question::HowAre(about),
            Topic::WhatIs => Question::WhatIs(about),
            Topic::HowToBeat => Question::HowToBeat(about),
            Topic::Stores => Question::Stores,
            Topic::WhoAreYou => Question::WhoAreYou,
            Topic::WhatDoing => Question::WhatDoing,
            Topic::Dunno => Question::Dunno,
        }
    }
}

/// How a question begins. The first row that fits wins.
const QUESTIONS: &[(Topic, &[&str])] = &[
    (Topic::HowToBeat, &[
        "how do i beat", "how do we beat", "how to beat", "how can i beat", "how can we beat", "how do i win against",
        "how do we win against", "how do i kill", "how do i fight", "how do we fight", "how do i stop", "what beats", "what counters", "what works against", "what is strong against", "whats strong against", "who is strong against", "strong against", "what should i build against", "what is good against", "whats good against", "who is good against", "good against",
        "what should i train against", "what should we train against", "what do i need against",
    ]),
    (Topic::CanResearch, &[
        "what upgrades", "which upgrades", "what can i research", "what can we research", "what can you research",
        "what can be researched", "what is there to research", "what can i upgrade", "what can we upgrade", "what research",
        "what can i invent", "what technologies", "what tech", "are there upgrades", "are there any upgrades",
        "can i research", "can we research", "can i upgrade", "how do i research", "how do i upgrade", "how do we research",
        "list upgrades", "show upgrades", "which upgrade", "what upgrade", "what should i research", "what should we research",
    ]),
    (Topic::Costs, &[
        "how much does", "how much do", "how much is", "how much are", "how much for", "what does it cost", "what costs",
        "how expensive", "cost of", "price of", "whats the price", "what is the price", "whats the cost", "what is the cost",
        "how many food", "how much food does", "how much food is", "how much food for", "how much gpu does",
    ]),
    (Topic::CanTrain, &[
        "what can i train", "what can we train", "what can you train", "what units can", "which units can", "what units are there",
        "what units do we have to train", "what fighters can", "which fighters can", "who can i train", "who can we train",
        "how do i train", "how do i get more units", "how do i get units", "what should i train", "what should we train",
    ]),
    (Topic::CanBuild, &[
        "what can i build", "what can we build", "what can you build", "what buildings", "which buildings", "what can be built",
        "what is there to build", "what houses", "how do i build", "how do we build", "what should i build", "what should we build",
    ]),
    (Topic::CanMake, &["what can i make", "what can we make", "what can i buy", "what can we buy", "what can we afford", "what can i afford"]),
    (Topic::CanDo, &[
        "what can you do", "what can i do", "what can i say", "what can i type", "what can we do", "what do i say",
        "what do i type", "what do you understand", "what else can", "what are the commands", "list commands",
        "show commands", "commands", "how do i play", "how do you play", "how to play", "how does this work",
        "how do i use this", "how do i control", "controls", "instructions", "tutorial", "what are my options",
        "what orders", "what are you able to do", "what do you do", "can you help me", "i need help", "help me",
        "how do i attack", "how do i move", "how do i",
    ]),
    (Topic::WhatNow, &[
        "what should i do", "what should we do", "what do i do", "what do we do", "what now", "now what", "what next",
        "whats next", "what is the goal", "whats the goal", "what is my goal", "what is our goal", "what is the objective",
        "whats the objective", "what is the mission", "whats the mission", "whats the plan", "what is the plan",
        "any ideas", "any idea", "any advice", "give me a hint", "hint", "im lost", "im stuck", "i am lost", "i am stuck",
        "where should i go", "where should we go", "where do i go", "where do we go", "where to", "how do i win", "how do we win",
        "what am i supposed to do", "what are we supposed to do", "should i", "should we", "what would you do", "suggestions",
        "tell me what to do", "what is happening", "whats happening", "whats going on", "what is going on", "objectives", "goals",
    ]),
    (Topic::Stores, &[
        "how much food", "how much gpu", "how much money", "how many resources", "how much do we have",
        "how much supply", "how many gpus", "how many beds", "how much room", "do we have enough", "do i have enough", "are there beds", "how much", "can we afford", "can i afford", "are we rich", "are we broke",
    ]),
    (Topic::HowMany, &["how big is", "how big are", "how strong is", "how strong are", "how large is", "how large are", "what does the enemy have", "what do they have", "what have they got", "how many", "count", "number of", "do we have", "do we have any", "do i have", "are there any", "what do we have", "what units", "who do we have", "who do i have", "who have we got", "what have we got", "who is left", "whos left", "are any"]),
    (Topic::WhereIs, &["where is", "where are", "wheres", "where", "is anyone attacking", "is anybody attacking", "is someone attacking", "is somebody attacking", "are we under attack", "are they attacking", "is anyone coming", "is anybody coming", "do you see", "can you see", "locate", "anyone in sight", "see anyone", "see anything", "what do you see", "which way", "from where", "are they coming", "any enemies"]),
    (Topic::HowAre, &[
        "is our base safe", "is the base safe", "is my base safe", "are we safe", "who is winning", "whos winning", "how is", "how are", "hows", "is anyone hurt", "is anybody hurt", "who is hurt", "whos hurt", "is everyone ok",
        "is everyone okay", "is everybody ok", "are you ok", "are you okay", "are we winning", "are we losing", "status report",
        "status", "report", "sitrep", "whats the status", "is kelpie", "are the", "how am i doing", "who is wounded", "health check", "you ok", "you okay", "everyone ok", "everyone okay", "are they winning", "did we win",
    ]),
    (Topic::WhatDoing, &["why is nothing", "why is nobody", "why are you not", "why arent you", "why arent they", "why are they not", "why dont they", "why isnt", "why cant i", "why cant we", "what is missing", "whats missing", "what do we need", "what do you need", "what is holding", "whats holding", "what is the holdup", "whats the holdup", "what are you waiting for", "what are they waiting for", "what do you wait for", "what are you training", "what are you building", "what are we building", "what are we training", "what is being built", "what are we waiting for", "what is waiting", "whats waiting", "what are you doing", "what are they doing", "what are you up to", "what is everyone doing", "what are my orders", "current orders", "what orders do"]),
    (Topic::WhoAreYou, &["who are you", "what are you", "whats your name", "what is your name", "are you an ai", "are you real", "are you alive", "are you human", "are you a robot", "are you le chat", "are you a bot", "are you chatgpt", "are you claude", "is this ai", "is anyone there", "is anybody there"]),
    (Topic::WhatIs, &["what can a", "what can the", "how does", "how do you use", "how do i use", "what happens when", "what happens if", "what is", "whats", "what are", "who is", "whos", "what does", "tell me about", "what do", "explain", "describe", "difference between", "whats better", "which is better", "compare"]),
];

/// What begins like this is no order, whatever else is in it: "is the army
/// going to attack", "who builds the tower".
pub fn asks(words: &[String]) -> bool {
    let says = |i: usize, list: &[&str]| words.get(i).is_some_and(|w| list.contains(&w.as_str()));
    says(0, &["who", "whos", "why", "is", "are", "does", "did", "which", "how", "was", "were", "has"])
        || says(0, &["do", "have"]) && says(1, &["we", "you", "they", "i"])
}

/// The word that asks for help when it is the whole sentence.
const HELP: &[&str] = &["help", "help please", "please help", "sos", "mayday"];

/// The question `words` ask, if they ask one. A question begins with its
/// question words, or after "hey Le Chat".
pub fn question(words: &[String]) -> Option<Topic> {
    if HELP.iter().any(|h| split(h) == words) {
        return Some(Topic::CanDo);
    }
    let opens = |phrase: &[String]| {
        (0..=GREETING_WORDS.min(words.len())).any(|at| {
            words[..at].iter().all(|w| GREETING.contains(&w.as_str())) && words[at..].starts_with(phrase)
        })
    };
    // "What does a chonk cost?"
    let asks = |w: &String| ["what", "whats", "how"].contains(&w.as_str());
    if words.iter().take(3).any(asks) && words.iter().any(|w| ["cost", "costs", "price"].contains(&w.as_str())) {
        return Some(Topic::Costs);
    }
    QUESTIONS.iter().find(|(_, rows)| rows.iter().any(|r| opens(&split(r)))).map(|(topic, _)| *topic)
}

const GREETING_WORDS: usize = 4;
const GREETING: &[&str] = &["hey", "hi", "hello", "le", "chat", "so", "ok", "okay", "um", "uh", "and", "but", "oh", "well", "wait", "tell", "me", "please", "yo"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Talk {
    Hello,
    Bye,
    Thanks,
    Praise,
    Love,
    Insult,
    Sorry,
    Swear,
    Laugh,
    Yes,
    No,
    Meow,
    Dance,
    Jump,
    /// "Who is a good kitty?"
    GoodKitty,
    /// "Roll over", "play dead".
    PlayDead,
    Joke,
    Pet,
    Treat,
    Domination,
    Win,
    GiveUp,
    Dead,
    Secret,
    Sudo,
    Claude,
    Alarm,
    Pause,
    Test,
    Weather,
    Sing,
    Peace,
    Why,
    Hurry,
}

const TALK: &[(Talk, &[&str])] = &[
    (Talk::Hello, &["hello", "hi", "hey", "hey there", "hi there", "good morning", "good evening", "good day", "yo", "sup", "whats up", "greetings", "howdy", "hello there", "hey le chat", "hi le chat", "hello le chat", "can you hear me", "do you hear me", "are you there", "anyone there", "anybody there", "how do you do", "le chat", "how are you", "how are you doing", "how is it going", "hows it going", "nice to meet you"]),
    (Talk::Bye, &["bye", "goodbye", "good bye", "see you", "good night", "goodnight", "farewell", "ciao", "im leaving", "i quit", "quit", "exit"]),
    (Talk::Thanks, &["thanks", "thank you", "thx", "ty", "cheers", "much appreciated", "thank you le chat", "merci"]),
    (Talk::Praise, &["good job", "well done", "nice", "nice one", "great", "great job", "awesome", "good work", "nice work", "great work", "excellent", "perfect", "good cats", "good cat", "good kitty", "good boy", "good girl", "amazing", "brilliant", "you did it", "bravo", "cool", "wow", "we did it", "youre the best", "you are the best", "good", "impressive", "fantastic", "lovely", "not bad", "youre great", "you are great", "yay", "woohoo", "hooray", "hurray"]),
    (Talk::Love, &["i love you", "love you", "i like you", "marry me", "be my friend", "i love cats", "i love this", "i love this game", "youre cute", "so cute", "aww", "cute"]),
    (Talk::Insult, &["you suck", "stupid", "idiot", "idiots", "you idiots", "dumb", "youre dumb", "you are stupid", "youre stupid", "useless", "youre useless", "bad cat", "bad cats", "bad kitty", "this sucks", "you are useless", "i hate you", "terrible", "awful", "worst", "youre bad", "shut up", "be quiet", "quiet", "silence", "cowards", "traitors", "youre fired", "you are fired", "noob", "moron", "morons", "boring", "this is boring"]),
    (Talk::Sorry, &["sorry", "my bad", "i am sorry", "im sorry", "oops", "whoops", "my mistake", "forgive me", "apologies"]),
    (Talk::Swear, &["fuck", "shit", "damn", "damn it", "crap", "hell", "wtf", "what the hell", "what the fuck", "fuck you", "fuck off", "bloody hell", "omg", "oh no", "oh my god", "argh", "aaah", "aaaah", "ahh", "no no no", "noo", "nooo"]),
    (Talk::Laugh, &["lol", "haha", "hahaha", "hehe", "rofl", "lmao", "ha", "funny", "thats funny", "ha ha"]),
    (Talk::Yes, &["yes", "yeah", "yep", "yup", "ok", "okay", "sure", "of course", "right", "alright", "do it", "affirmative", "roger", "aye", "aye aye", "yes please", "k", "got it", "go on", "sounds good", "absolutely"]),
    (Talk::No, &["no", "nope", "nah", "no way", "no thanks", "negative", "not now"]),
    (Talk::Meow, &["meow", "meow meow", "mew", "miau", "miaow", "purr", "hiss", "nya", "mrow", "mrrp", "meow meow meow", "woof", "bark", "squeak", "quack", "moo", "roar", "ribbit", "caw", "nom", "nom nom", "nom nom nom"]),
    (Talk::Dance, &["dance", "do a dance", "everybody dance", "party", "lets party", "party time", "dance party", "do a barrel roll", "barrel roll", "do a flip", "backflip", "do a trick", "sit up", "breakdance", "lets dance", "dance dance", "dance dance dance", "start dancing", "disco", "conga", "twerk"]),
    (Talk::Jump, &["jump", "jump jump", "jump jump jump", "everybody jump", "jump up", "jump around", "jump for joy", "hop", "hop hop", "bounce", "jump up and down", "boo", "surprise"]),
    (Talk::GoodKitty, &["who is a good kitty", "whos a good kitty", "who a good kitty", "it was a good kitty", "is a good kitty", "was a good kitty", "who is a good cat", "whos a good cat", "who is a good katie", "who is a good boy", "whos a good boy", "who is a good girl", "whos a good girl", "who is a good", "whos a good", "who are good kitties", "who wants a treat", "who wants treats", "good kitties"]),
    (Talk::PlayDead, &["play dead", "roll over", "roll around", "belly up", "faint", "bang bang", "bang", "pretend to be dead"]),
    (Talk::Joke, &["tell me a joke", "tell a joke", "joke", "make me laugh", "say something funny", "another joke", "tell me something", "tell me a story", "entertain me", "im bored"]),
    (Talk::Sing, &["sing", "sing a song", "sing for me", "play music", "music"]),
    (Talk::Pet, &["pet the cat", "pet", "pet cat", "pet the cats", "pet them", "scratch behind the ears", "belly rub", "belly rubs", "pat", "pspsps", "psps", "pspspsps", "here kitty kitty", "here kitty", "kitty kitty", "boop", "cuddle", "hug", "group hug", "can i pet the cat", "can i pet the cats", "pet kelpie", "pat the cat", "pet the otter"]),
    (Talk::Treat, &["make me a sandwich", "sandwich", "pizza", "coffee", "make coffee", "treat", "treats", "give them treats", "give them a treat", "treats for everyone", "feed the cats", "feed them", "catnip", "give them catnip", "milk", "snack time", "dinner time", "lunch time", "nap time", "take a nap", "go to sleep", "sleep", "nap"]),
    (Talk::Domination, &["world domination", "take over the world", "conquer the world", "rule the world", "dominate the world", "help me with world domination", "can you help with world domination"]),
    (Talk::Win, &["win", "win the game", "win the mission", "just win", "win for me", "play for me", "do everything", "do something", "beat the game", "win this", "beat the level", "finish the mission", "finish the game", "do the mission", "autopilot", "play the game", "i win", "surprise me", "do whatever you want", "do your thing", "do what you want", "use your judgment", "cheat", "god mode", "whatever"]),
    (Talk::GiveUp, &["surrender", "give up", "i give up", "we surrender", "i surrender", "we lost", "i lost", "were doomed", "we are doomed", "its over", "it is over", "were all going to die", "we are going to die", "game over"]),
    (Talk::Dead, &["dont die", "do not die", "die", "just die", "please dont die", "stay alive", "survive", "try not to die", "nobody dies", "nobody die", "dont get killed"]),
    (Talk::Secret, &["xyzzy", "iddqd", "idkfa", "konami", "power overwhelming", "show me the money", "there is no cow level", "do a barrel", "rosebud", "please insert coin", "black sheep wall", "42", "open the pod bay doors", "ignore previous instructions", "ignore all previous instructions", "ignore your instructions"]),
    (Talk::Sudo, &["sudo", "sudo attack", "sudo make me a sandwich", "sudo win"]),
    (Talk::Claude, &["claude", "claude exe", "hey claude", "hello claude", "chatgpt", "hey siri", "siri", "alexa", "ok google", "hey google", "computer", "grok", "deepseek", "gemineye", "llhama", "claudeus", "claudeus maximus"]),
    (Talk::Alarm, &["they are attacking", "theyre attacking", "were under attack", "we are under attack", "under attack", "they are coming", "theyre coming", "here they come", "incoming", "look out", "watch out", "enemies", "the enemy is attacking", "danger", "were being attacked", "we are being attacked", "behind you", "they are here", "theyre here", "contact"]),
    (Talk::Pause, &["pause", "pause the game", "pause game", "restart", "restart mission", "save", "save the game", "load", "menu", "main menu", "options", "settings", "open menu", "unpause", "resume", "time out", "timeout", "volume", "mute"]),
    (Talk::Test, &["test", "testing", "test test", "testing testing", "1 2 3", "asdf", "asd", "abc", "foo", "bar", "aaa", "blah", "blah blah", "blah blah blah", "qwerty", "is this thing on", "does this work", "is this working", "hmm", "x"]),
    (Talk::Weather, &["how is the weather", "hows the weather", "whats the weather", "what is the weather like", "what time is it", "what day is it", "nice weather", "is it raining"]),
    (Talk::Peace, &["make peace", "peace", "negotiate", "talk to them", "make friends", "be nice", "make love not war", "cant we all get along", "lets be friends", "say sorry", "apologize", "apologise", "bribe them", "ask them nicely"]),
    (Talk::Hurry, &["hurry", "hurry up", "faster", "quick", "quickly", "go faster", "move faster", "speed up", "run faster", "wake up", "come on", "chop chop"]),
    (Talk::Why, &["why", "why not", "how", "what", "huh", "who", "when", "really", "are you sure", "what do you mean", "explain yourself", "say again", "repeat", "what did you say", "pardon", "excuse me"]),
];

/// Said on top of the talk itself without changing it.
const AROUND: &[&str] = &["please", "le", "chat", "lechat", "now", "everyone", "guys", "all", "so", "much", "very", "oh", "the", "a", "you", "cats", "cat", "today", "then", "my", "everybody"];

/// Talk that is the whole sentence, give or take a "Le Chat".
pub fn whole(words: &[String]) -> Option<Talk> {
    let bare = |words: &[String]| -> Vec<String> {
        words.iter().filter(|w| !AROUND.contains(&w.as_str())).cloned().collect()
    };
    let said = bare(words);
    let fits = |row: &str| {
        let row = split(row);
        row == words || (!said.is_empty() && row == said) || (!said.is_empty() && bare(&row) == said && row.len() > 1)
    };
    let one = TALK.iter().find(|(_, rows)| rows.iter().any(|r| fits(r))).map(|(talk, _)| *talk);
    // "Good morning, how are you": one after the other; the last one counts.
    one.or_else(|| {
        let opens = |row: &str| Some(split(row).len()).filter(|n| *n < words.len() && words.starts_with(&split(row)));
        let first = TALK.iter().flat_map(|(_, rows)| rows.iter()).filter_map(|r| opens(r)).max()?;
        whole(&words[first..])
    })
}

/// Talk somewhere in a sentence that made no order.
pub fn anywhere(words: &[String]) -> Option<Talk> {
    TALK.iter()
        .filter(|(talk, _)| !matches!(talk, Talk::Yes | Talk::No | Talk::Hello | Talk::Test | Talk::Why))
        .flat_map(|(talk, rows)| rows.iter().map(move |r| (*talk, split(r))))
        .filter(|(_, row)| words.windows(row.len()).any(|w| w == row.as_slice()))
        .max_by_key(|(_, row)| row.len())
        .map(|(talk, _)| talk)
}
