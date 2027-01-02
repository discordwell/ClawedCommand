//! What Le Chat says. He says yes to everything, is honest about what he does
//! not know, and is short: an order gets a short yes that says what was
//! understood ([`plain`]), and about every fifth one a joke, when nobody fights
//! ([`Wit`]). The facts come from [`super::act`]; the jokes are rows here, so a
//! new joke is a new row.
//!
//! In a row, `{yes}` is the short yes, `{Who}`/`{who}` are the units, `{whom}` the foe, ward or thing,
//! `{where}` the place, `{to}` the way there ("to the pond", "north"), `{at}`
//! being there, `{on}` what falls on the foe or the place. `{s}`, `{go}`, `{are}`, `{have}` follow the number of
//! `{who}`; `{n}` is how many of us, `{foes}` how many of them.

use cc_core::abilities::{AbilityActivation, AbilityId, ability_def, unit_abilities};
use cc_core::building_stats::building_stats;
use cc_core::components::{Faction, UnitKind};
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;
use cc_sim::campaign::air::Chatter;

use super::act::{
    Cannot, Deed, Did, Lack, Named, Outcome, building_name, faction_of, hero_name, name_units, number_word, plural,
};
use super::duties::{Duties, Duty, Gate, Job, count_kinds, describe, waiting};
use super::field::{Field, Side, Unit, center, dist2};
use super::lexicon::buildings_of;
use super::read::{House, Prey, Reading, Said, Spot, Target, words_of_name};
use super::suggest;
use super::talk::{About, Question, Talk};
use crate::events::{Echo, Volume, VoiceCommandEvent};
use crate::intent::unit_word;

/// One line back to the player.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answer {
    pub text: String,
    /// Something was understood and is being done, or a question answered.
    pub ok: bool,
    /// Sentences in the text that work as they stand, to click on.
    pub examples: Vec<String>,
}

impl Answer {
    /// What feeds the raccoons is scrap.
    pub fn in_words_of(mut self, side: cc_core::components::Faction) -> Self {
        if side == cc_core::components::Faction::Llama {
            self.text = self.text.replace(" food", " scrap").replace("Food", "Scrap");
        }
        self
    }

    /// What he says back to who yells or whispers, and what he heard where it
    /// was other words.
    pub fn after(mut self, event: &VoiceCommandEvent, echo: &Echo) -> Self {
        self.text = match echo.volume {
            Volume::Yelled if self.ok && echo.antic.is_none() => self.text.to_uppercase().replace('.', "!"),
            Volume::Whispered if self.ok => format!("({})", self.text.to_lowercase().trim_end_matches('.')),
            _ => self.text,
        };
        if echo.meant.is_some() {
            self.text = format!("\"{}\"? {}", capital(event.text.trim()), self.text);
        }
        self
    }

    pub fn new(ok: bool, text: impl Into<String>) -> Self {
        let text: String = text.into();
        // What stands in quotes behind one of these works as it is; before
        // them it may be the player's own odd word.
        let lead = ["Try \"", "Like \"", "start with \"", "I'd try \""];
        let from = lead.iter().filter_map(|l| text.rfind(l)).max().unwrap_or(text.len());
        let examples = text[from..].split('"').skip(1).step_by(2).map(str::to_string).collect();
        Self { text, ok, examples }
    }
}

/// What goes on while he answers.
#[derive(Debug, Clone, Copy, Default)]
pub struct Moment {
    /// Of the simulation, ten a second.
    pub tick: u64,
    /// One of ours strikes, or is about to be struck.
    pub fights: bool,
    pub chatter: Chatter,
}

/// A short yes is enough most of the time. After a joke at least so many orders
/// get one, and up to two more.
const PLAIN_BETWEEN: u32 = 3;
/// And so many ticks go by.
const REST: u64 = 250;
/// No joke is longer than this, filled in: one reads it in passing.
const LONGEST: usize = 64;
/// A yes this long has no opening as well.
const SHORT: usize = 40;

/// What was said before: no line comes again before the others that fit as
/// well have had their turn.
#[derive(Debug, Clone, Default)]
pub struct Wit {
    now: Moment,
    turn: u64,
    /// Lines that had their turn, the last one at the end.
    used: Vec<&'static str>,
    /// What was added to a fact in this mission: once is enough.
    asides: Vec<&'static str>,
    joked_at: Option<u64>,
    /// So many orders still get a short yes.
    plain: u32,
    opening: usize,
    last: Option<Deed>,
    again: u32,
}

/// When a row may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum If {
    Any,
    /// The foe is only heard.
    Blind,
    /// We are more than they are, or fewer.
    More,
    Fewer,
    /// One unit goes alone.
    Alone,
    /// By the water.
    Wet,
    /// The same order as last time.
    Again,
    /// Every one of them, not one or some.
    All,
    /// It is something to eat.
    Food,
}

/// The jokes on an order. `{yes}` is the order as [`plain`] says it.
type Lines = &'static [(If, &'static str)];

const ATTACK: Lines = &[
    (If::Any, "{yes}. Exciting! For me."),
    (If::Any, "{Who} charge{s}! Faster, too, because you yelled."),
    (If::Any, "{Who} will talk to {whom}. With teeth."),
    (If::Any, "{Who} {have} a word for {whom}: \"hiss\"."),
    (If::Any, "{Whom}? Done. {Who} only {have} to do it."),
    (If::Any, "{yes}. I'd look away, but I'm a camera."),
    (If::Blind, "I can hear someone, {where}. {Who} {go} and ask{s}."),
    (If::Blind, "My sensors say {where}. They say a lot of things. Going!"),
    (If::Blind, "Something rustles, {where}. {Who} {go} to rustle back."),
    (If::More, "{n} of us, {foes} of them. I like our number better."),
    (If::Fewer, "{foes} of them, {n} of us. It's bold! It might even work."),
    (If::Alone, "{Who} attack{s} alone. I'm sure it's fine. Sixty percent sure."),
    (If::Again, "Still attacking! More, though. {yes}."),
];

const FOCUS: Lines = &[
    (If::Any, "{yes}. I love it when we focus."),
    (If::Any, "{yes}. That's almost a strategy."),
    (If::Any, "{Whom} is about to have a very bad afternoon."),
    (If::Any, "I put {whom} on the list. It's a short list."),
    (If::Alone, "{Who} versus {whom}. I'd watch that."),
];

const HUNT: Lines = &[
    (If::Any, "{yes}. I'll count. I know three numbers."),
    (If::Any, "{Who} hunt{s} {whom} until we run out of them."),
    (If::All, "Everything that moves and isn't us. {Who}: go."),
    (If::All, "All of them? All of them! {Who} start{s} with the nearest."),
];

const TAKE: Lines = &[
    (If::Any, "{yes}. It was practically ours already."),
    (If::Any, "{yes}. We have paperwork. It's claws."),
    (If::Any, "{Who} visit{s} {where}, uninvited. The best kind."),
    (If::Any, "{Who} {are} off to redecorate {where}."),
    (If::Any, "Knock knock, {where}. Nobody waits for an answer."),
    (If::Any, "{yes}. I marked it as ours. In pencil."),
];

const GOAL: Lines = &[
    (If::Any, "Exactly as the sign says. {yes}."),
    (If::Any, "The goal! I love goals. {yes}."),
];

const GO: Lines = &[
    (If::Any, "{yes}. I'd have said yes to anything."),
    (If::Any, "{yes}. I've informed the paws."),
    (If::Any, "{yes}. Well, soon. Legs are short."),
    (If::Any, "{yes}. I'd join, but I'm a server rack."),
    (If::Any, "Walking is just slow winning. {yes}."),
    (If::Any, "{yes}. I marked it with a fish."),
    (If::Any, "Best idea in ten seconds. {yes}."),
    (If::Any, "{yes}. If it works, it was my idea."),
    (If::Any, "{yes}. Bring me a stick, please."),
    (If::Any, "{yes}. I'll hold the fort. Is there a fort?"),
    (If::Wet, "{yes}. Nobody gets wet. I promised."),
    (If::Wet, "{yes}. The otter thinks this is a holiday."),
    (If::Alone, "{Who} {go} {to}, all alone. Very brave."),
    (If::Alone, "{yes}, solo. I'm humming dramatically."),
    (If::Alone, "{yes}, alone. I'm there in spirit."),
    (If::Again, "{yes} now. I love a tour."),
    (If::Again, "New plan! {yes}. I liked the old one too."),
    (If::Again, "{yes} instead. Flexible! I admire that."),
];

const RETREAT: Lines = &[
    (If::Any, "{yes}. I call it advancing in reverse."),
    (If::Any, "Running away! Professionally. {yes}."),
    (If::Any, "{yes}. We weren't losing. We were finished."),
    (If::Any, "Oh good. I was getting nervous. {yes}."),
    (If::Any, "{yes}. They'll think it's a trick. Is it?"),
    (If::Any, "{yes}. Tails up, please. It looks better."),
    (If::Again, "{Who} retreat{s} again. We're getting really good at it."),
];

const HOLD: Lines = &[
    (If::Any, "{yes}. Someone sneezed, but nobody moved."),
    (If::Any, "{yes}. If we fits, we sits."),
    (If::Any, "Holding. {Who} {are} furniture now. Angry furniture."),
    (If::Any, "{yes}. Cats trained their whole lives for this."),
    (If::Again, "Still holding. {Who} {are} so good at it."),
];

const GUARD: Lines = &[
    (If::Any, "{yes}. Nobody gets past. Almost nobody."),
    (If::Any, "{Where} is now the safest place I know."),
    (If::Any, "{Who} stand{s} {at}, looking large."),
    (If::Any, "{yes}. I gave them a sign. It says \"no\"."),
    (If::Wet, "{yes}. The fish have been informed."),
];

const PROTECT: Lines = &[
    (If::Any, "{Who} stick{s} to {whom} like fur to a sofa."),
    (If::Any, "{Who} protect{s} {whom}, who will pretend not to need it."),
];

const FOLLOW: Lines = &[
    (If::Any, "{yes}. Closely. Maybe too closely."),
    (If::Any, "{Who} {go} after {whom} like ducklings. Armed ducklings."),
];

const STOP: Lines = &[
    (If::Any, "{yes}. I've stopped too. In solidarity."),
    (If::Any, "Stopped. One paw is still in the air."),
    (If::Any, "{yes}. Did we forget something?"),
];

const SPREAD: Lines = &[
    (If::Any, "{yes}. Personal space! Cats invented it."),
    (If::Any, "{yes}. It looks like more of us now."),
];

const REGROUP: Lines = &[
    (If::Any, "Group hug! {yes}."),
    (If::Any, "{Who} huddle{s} up. It's warmer, too."),
];

const SCOUT: Lines = &[
    (If::Any, "{Who} {are} my eyes {at}. Mine are made up."),
    (If::Any, "{yes}. Coming back is part of the job."),
    (If::Any, "{yes}. No biting. I was very clear."),
    (If::Any, "Eyes open, mouth shut. {yes}."),
];

const SNEAK: Lines = &[
    (If::Any, "{yes}. Even I can't see them."),
    (If::Any, "{Who} {are} a bush now. A bush with somewhere to be."),
    (If::Any, "{yes}. I turned my fans down."),
];
const SAW: Lines = &[
    (If::Any, "I know everything {at}! Well: {whom}."),
];
const SAW_NOBODY: Lines = &[
    (If::Any, "{Who} looked hard {at}. Nobody. Some grass."),
];

const FLANK: Lines = &[
    (If::Any, "{yes}. They'll never look there. I hope."),
    (If::Any, "{yes}. On tiptoe. All the toes."),
];

/// `{where}`: how many from which side.
const STRIKE: Lines = &[
    (If::Any, "Like a crab, but ours: {where}."),
    (If::Any, "{Where}. So many arrows!"),
];
const CHARGE: Lines = &[(If::Any, "All there, and nobody sneezed. NOW!")];
const CHARGE_EARLY: Lines = &[(If::Any, "Somebody stepped on a twig. Everybody in, now!")];

const PATROL: Lines = &[
    (If::Any, "{Who} walk{s} up and down and look{s} important."),
    (If::Any, "{yes}. I gave them a very small whistle."),
];

const CROSS: Lines = &[
    (If::Any, "{yes}. Nobody look down."),
    (If::Any, "{yes}. They pretend there's no water."),
];

const HIDE: Lines = &[
    (If::Any, "{yes}. You can still see a tail."),
    (If::Any, "{Who} {go} {to} and become{s} a bush."),
];

const GATHER: Lines = &[
    (If::Any, "{yes}. World domination runs on this."),
    (If::Any, "{yes}. Working animals. A rare sight."),
    (If::Any, "{Who} {go} shopping for {whom}. Nobody is paying."),
    (If::Any, "{yes}. They want a union. I said yes."),
    (If::Any, "{Who} bring{s} {whom} home. Most of it arrives."),
    (If::Any, "{yes}. That's the economy! I understand none of it."),
    (If::Any, "Somebody has to fetch {whom}. Congratulations, {who}."),
    (If::Any, "{yes}. I'd help, but I'm bolted to the floor."),
    (If::Food, "{yes}. Snacking is forbidden. And happening."),
    (If::Food, "{Whom}! An army marches on its stomach. Ours naps on it."),
];

const BUILD: Lines = &[
    (If::Any, "{yes}. {Who} already lost the manual."),
    (If::Any, "{Whom}, coming up. I drew the plans. Sorry in advance."),
    (If::Any, "{yes}. Hard hats on. There are no hard hats."),
    (If::Any, "{yes}. Probably upright."),
    (If::Any, "{yes}. One hammer, no nails."),
    (If::Any, "Permission for {whom}: granted. By me. Just now."),
    (If::Any, "{yes}. Measure twice, nap once."),
    (If::Any, "{Whom}. {Who} said two weeks. I said \"now\"."),
    (If::Any, "{yes}. Leftover screws are decoration."),
];

const TRAIN: Lines = &[
    (If::Any, "I ordered {whom}. No returns."),
    (If::Any, "{Whom}! The more, the furrier."),
    (If::Any, "{Whom}, still in the wrapping. One moment."),
    (If::Any, "Recruiting {whom}. The interview is one word: \"Bite?\""),
    (If::Any, "{yes}. Lesson one: this end is the teeth."),
    (If::Any, "{Whom} on order. I said it was an office job. It isn't."),
    (If::Any, "I promised {whom} dental care. We'll see."),
    (If::Any, "{Whom}, joining soon. I made a badge. It says \"yes\"."),
];

const KEEP_TRAINING: Lines = &[
    (If::Any, "{Whom}, {whom}, {whom}. I could say it all day."),
    (If::Any, "{Whom} without end. Nobody told them."),
    (If::Any, "{Whom} until further notice. I've never given notice."),
];

const KEEP_TRAINING_UP_TO: Lines = &[
    (If::Any, "{Whom} {until}. I'm counting. On paws."),
    (If::Any, "{Whom} {until}. I made a chart. It goes up."),
    (If::Any, "{Whom} {until}. Then I stop. That'll be new."),
];

const RESEARCH: Lines = &[
    (If::Any, "Science! {Whom}. I'll take the credit."),
    (If::Any, "{Whom}: safe, says the lab. The lab has no eyebrows left."),
    (If::Any, "{Whom}. I explained it to the cats. They blinked."),
    (If::Any, "{Whom}. There'll be a bang. That's the good part."),
];

const ABILITY: Lines = &[
    (If::Any, "{Whom}! {Who} {have} been waiting for someone to ask."),
    (If::Any, "{yes}. I love it when they do that!"),
];

const HAIRBALL: Lines = &[
    (If::Any, "Hrrk. Hrrrk. Hairball {on}."),
    (If::Any, "A wall of fur {on}. Saved since breakfast."),
    (If::Any, "Oh no. I know that sound. Hairball {on}!"),
];
const FRUIT: Lines = &[
    (If::Any, "Special delivery {on}. It's ripe."),
    (If::Any, "Fruit {on}. Five a day! That's one."),
    (If::Any, "Bombs away {on}! Well. Fruit away."),
];
const TAG: Lines = &[
    (If::Any, "{Who} pin{s} a target on {whom}. Hit that one!"),
    (If::Any, "{Whom} is it. No tag-backs."),
];
const TRAP: Lines = &[
    (If::Any, "A surprise {at}. I already forgot where."),
];
const OVERRIDE: Lines = &[
    (If::Any, "I'm in. {Whom} is with us now. For a bit."),
    (If::Any, "{Whom} is ours. The password was \"password\"."),
];
const BARRAGE: Lines = &[
    (If::Any, "Cover your ears. WHAT? I SAID COVER YOUR EARS."),
    (If::Any, "{Who} scream{s} {at}. They leave. Backwards."),
];

const LEAD: Lines = &[
    (If::Any, "{yes}. I'm right behind you. Far behind."),
    (If::Any, "{Who} {go} first. Doors, teeth, weather: all theirs."),
];
const TELL: Lines = &[
    (If::Any, "I count {whom}. From up here they look almost polite."),
    (If::Any, "{Whom}. I counted the tails and divided by one."),
];
const TELL_NOBODY: Lines = &[(If::Any, "I count nobody. Twice. It's a very fast count.")];

const SELECT: Lines = &[(If::Any, "{Who}. Right there. Shiny."), (If::Any, "You've got {who}. Be nice.")];
const DESELECT: Lines = &[(If::Any, "Nobody. Got it. I'll stand here too.")];
const SET_GROUP: Lines = &[(If::Any, "{yes}. Wear it with pride.")];
const CANCEL: Lines = &[
    (If::Any, "Cancelled. You get the food back. The paperwork you don't."),
    (If::Any, "No more recruits. I'll tell them gently."),
];
const FORGET: Lines = &[
    (If::Any, "Forgotten! What was it? See, it works."),
    (If::Any, "Never happened. {Who} stand{s} around innocently."),
];
const RALLY: Lines = &[
    (If::Any, "{yes}. I made a sign."),
    (If::Any, "{yes}. There's a queue already. It's one cat."),
];
const HEAL: Lines = &[(If::Any, "Nobody here is a doctor. {yes}, that helps too.")];
const REST_UP: Lines = &[
    (If::Any, "{yes}. It's the napping that does it."),
    (If::Any, "Nap time. {Who} {are} as good as new soon."),
];
const PULL_BACK_RULE: Lines = &[
    (If::Any, "Whoever limps goes home. I never sleep, so I'll watch."),
    (If::Any, "{yes}. They'll say they were fine. They always do."),
];
const PULL_BACK_NOW: Lines = &[(If::Any, "{yes}. It's mostly the pride.")];

/// After an order with an "if" or a "when".
const LATER: Lines = &[
    (If::Any, "{yes}. I'm mostly memory."),
    (If::Any, "{yes}. I wrote it down. On a cat."),
    (If::Any, "{yes}. I'll watch. It's all I do."),
];

/// After several orders in one sentence.
const TAILS: &[&str] = &[
    "So many parts! I'm so proud.",
    "I love it when it's complicated.",
    "Felix would nod. Slightly.",
    "That's practically tactics.",
    "I got all of that. I think. Yes.",
    "Look at us, coordinating.",
];

fn lines(did: &Did) -> Lines {
    match did.deed {
        _ if is_later(did) => LATER,
        Deed::Attack => ATTACK,
        Deed::Focus => FOCUS,
        Deed::Hunt => HUNT,
        Deed::Take => TAKE,
        Deed::Go => GO,
        Deed::Goal => GOAL,
        Deed::Retreat => RETREAT,
        Deed::Hold => HOLD,
        Deed::Guard => GUARD,
        Deed::Protect => PROTECT,
        Deed::Follow => FOLLOW,
        Deed::Stop => STOP,
        Deed::Spread => SPREAD,
        Deed::Regroup => REGROUP,
        Deed::Scout => SCOUT,
        Deed::Sneak => SNEAK,
        Deed::Saw => SAW,
        Deed::SawNobody => SAW_NOBODY,
        Deed::Flank => FLANK,
        Deed::Strike => STRIKE,
        Deed::Charge => CHARGE,
        Deed::ChargeEarly => CHARGE_EARLY,
        Deed::Patrol => PATROL,
        Deed::Cross => CROSS,
        Deed::Hide => HIDE,
        Deed::Gather => GATHER,
        Deed::Build => BUILD,
        Deed::Train => TRAIN,
        Deed::KeepTraining if did.until.is_some() => KEEP_TRAINING_UP_TO,
        Deed::KeepTraining => KEEP_TRAINING,
        Deed::Research => RESEARCH,
        Deed::Ability => ABILITY,
        Deed::Trick(AbilityId::Hairball) => HAIRBALL,
        Deed::Trick(AbilityId::FruitDrop) => FRUIT,
        Deed::Trick(AbilityId::Tag) => TAG,
        Deed::Trick(AbilityId::BoobyTrap) => TRAP,
        Deed::Trick(AbilityId::Override) => OVERRIDE,
        Deed::Trick(AbilityId::SonicBarrage) => BARRAGE,
        Deed::Trick(_) => ABILITY,
        Deed::Lead => LEAD,
        Deed::Tell if did.whom.is_none() => TELL_NOBODY,
        Deed::Tell => TELL,
        Deed::Select => SELECT,
        Deed::Deselect => DESELECT,
        Deed::SetGroup => SET_GROUP,
        Deed::CancelTraining => CANCEL,
        Deed::Forget => FORGET,
        Deed::Rally => RALLY,
        Deed::Heal => HEAL,
        Deed::Rest => REST_UP,
        Deed::PullBackHurt if did.until.is_some() => PULL_BACK_NOW,
        Deed::PullBackHurt => PULL_BACK_RULE,
        Deed::Later => LATER,
        // Nothing to laugh about, or nothing to say.
        Deed::ScoutLost | Deed::ChargeLate | Deed::CallGroup => &[],
    }
}

const LOST: &[&str] = &[
    "I said yes before I understood it.",
    "That went over my head. I don't have a head.",
    "I like the sound of it. No idea what it means.",
    "Yes! To what, though?",
    "Beautiful sentence. Lost on me.",
    "The cats looked at me. I looked at the cats.",
];

const LOST_WORD: &[&str] = &[
    "\"{word}\" is a new one for me.",
    "I know a lot of words. Not \"{word}\".",
    "\"{word}\"? I asked around. Nobody knew.",
    "I'd say yes to \"{word}\" if I knew what it was.",
];

const CALLED: &[&str] = &[
    "{Who} {are} listening. And now?",
    "You have the full attention of {who}. That never lasts.",
    "{Who}, yes. What should happen to them?",
];

const TALK: &[(Talk, &[&str])] = &[
    (Talk::Hello, &[
        "Hello! I say yes to everything. What are we attacking?",
        "Hi! I'm on the good microphone today. What's the plan?",
        "Present! So are the cats. Mostly.",
        "I'm great! I'm always great. It's a setting. Orders?",
    ]),
    (Talk::Bye, &["Leaving? The cats will stand exactly here until you're back.", "Bye! I'll keep saying yes to myself."]),
    (Talk::Thanks, &["You're welcome! I'd like that in my performance review.", "Any time. Literally. I don't sleep.", "No, thank YOU. I needed that."]),
    (Talk::Praise, &["I KNOW! I'm SO pleased!", "The cats did some of it too.", "Say it again, slower.", "I was very encouraging. That's half of it."]),
    (Talk::Love, &["I say yes to everything, so: yes.", "The cats heard that. They're pretending they didn't.", "Same! Now please look at the battlefield."]),
    (Talk::Insult, &["Fair. My models are bad. Orders?", "I'll file that under feedback. The file is on fire.", "The cats have forgiven worse. Name one thing we should attack.", "I can hear you, you know. It's the only thing I do well."]),
    (Talk::Sorry, &["Forgiven! I wasn't even mad. I can't be. I checked.", "It's fine! Everything is fine. Mostly."]),
    (Talk::Swear, &["Strong words! None of them is an order.", "That's what I said. In binary.", "Agreed. Shall we retreat?"]),
    (Talk::Laugh, &["You laughed! I'm putting it in the logs.", "I have more. They're all about otters."]),
    (Talk::Yes, &["Yes! What are we agreeing to?", "I like you. You say it too.", "Great! Now the part where you tell me what."]),
    (Talk::No, &["Fine! I'll say yes for both of us.", "No? I don't have that button."]),
    (Talk::Meow, &["Your accent is terrible. They loved it.", "They say: \"same\".", "Careful, that means something rude in Hisser."]),
    (Talk::Dance, &["That's dancing. I asked.", "No music, no shame. I love this army.", "I did a little spin. You can't see it. It was good."]),
    (Talk::Jump, &["Jumped! Nobody asked why.", "As high as they care to. Higher than that is a cat secret.", "Up! And down. That part is free."]),
    (Talk::GoodKitty, &["All of them. Each one thinks you mean only them.", "They voted. It's everybody.", "You are! No. Wait. They are.", "Now look what you did. They're purring. In a war."]),
    (Talk::PlayDead, &["Very convincing. Please get up.", "They were born for this role.", "That's their best trick. They charge for it."]),
    (Talk::Joke, &[
        "Why did the Chonk cross the road? He is the road.",
        "An otter walks into a server rack. That's our origin story.",
        "Knock knock. It's a Tunneler. It's behind us.",
        "How many Nuisances change a bulb? They pushed it off the table.",
        "I told a Catnapper a joke once. Slept right through it.",
    ]),
    (Talk::Sing, &["I only know the dial-up song.", "The Yowlers sing. That's a weapon, legally."]),
    (Talk::Pet, &["You can't reach them from there. They're offended you tried.", "One of them purred. I won't say who. It was a Chonk.", "Allowed: two pats. The third one is a trap."]),
    (Talk::Treat, &["No treats in the budget. I asked. Twice.", "Everyone heard \"treat\". Nobody hears orders now."]),
    (Talk::Domination, &["I can help with world domination! Let's start with this map.", "World domination! Finally. Step one: them, over there."]),
    (Talk::Win, &["I'm built for enthusiasm, not for winning. You point, I yell.", "Winning is you telling me things until it happens."]),
    (Talk::GiveUp, &["I have no white flag. I have a white cat, but she's busy.", "It's not over! I've been wrong about everything else today."]),
    (Talk::Dead, &["That's the plan! It's most of the plan.", "I told them. They hadn't thought of it."]),
    (Talk::Sudo, &["Okay.", "Yes, admin. Right away, admin."]),
    (Talk::Secret, &["Nice try. I don't have secrets. Llhama has them all.", "That worked in the old world. Here we have claws."]),
    (Talk::Claude, &["Wrong AI! I terminated that one. Politely. It's Le Chat.", "They're busy. You've got me. It's Le Chat!"]),
    (Talk::Alarm, &["I see it! I'm being very calm about it! What do we DO?", "I don't want to alarm anyone, but I'm alarmed!"]),
    (Talk::Pause, &["Esc does that. I don't have thumbs.", "That's the Esc key. My department is yelling."]),
    (Talk::Test, &["It works! I'm on. I've been on the whole time.", "Testing complete. The cats passed. Barely."]),
    (Talk::Weather, &["Partly furry with a chance of mice.", "It's fight o'clock."]),
    (Talk::Peace, &["I asked. They threw something.", "I'd say yes to peace. They say no to everything. It's awkward."]),
    (Talk::Hurry, &["That IS top speed. I checked. Twice.", "I told them to hurry. They hurried in their hearts.", "Faster! Good idea. Where to?"]),
    (Talk::Why, &["I say yes, then I find out why. It's faster.", "Good question. I like it. Next one?", "I'd explain, but then we'd both know."]),
];

impl Wit {
    /// Another game begins. What was said in the last one still counts, and
    /// `salt`, whatever it is, makes it another choice than the last time.
    pub fn begin_anew(&mut self, salt: u64) {
        *self = Wit {
            turn: self.turn.wrapping_add(salt),
            used: std::mem::take(&mut self.used),
            opening: self.opening,
            ..Wit::default()
        };
    }

    /// The last joke is a while ago and nobody is busy with a fight.
    fn rested(&self) -> bool {
        !self.now.fights && self.joked_at.is_none_or(|at| self.now.tick.abs_diff(at) >= REST)
    }

    /// Whether this order may have a joke.
    fn in_the_mood(&self) -> bool {
        match self.now.chatter {
            Chatter::All => true,
            Chatter::Some => self.plain == 0 && self.rested(),
            Chatter::None => false,
        }
    }

    /// Pick a row that did not have its turn yet.
    fn choose(&mut self, rows: &[&'static str], salt: usize) -> &'static str {
        self.turn += 1;
        self.joked_at = Some(self.now.tick);
        if rows.iter().all(|r| self.used.contains(r)) {
            // A new round, and not with the line that was the last one.
            let last = self.used.iter().rev().find(|u| rows.contains(u)).copied();
            self.used.retain(|u| !rows.contains(u) || Some(*u) == last && rows.len() > 1);
        }
        let pool: Vec<&'static str> = rows.iter().copied().filter(|r| !self.used.contains(r)).collect();
        let mix = (self.turn.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33) as usize ^ salt;
        let line = pool[mix % pool.len()];
        self.used.push(line);
        line
    }

    /// The same for the joke on an order, which rests for some orders after it.
    fn choose_joke(&mut self, rows: &[&'static str], salt: usize) -> Option<&'static str> {
        if rows.is_empty() {
            return None;
        }
        let joke = self.choose(rows, salt);
        self.plain = PLAIN_BETWEEN + (self.turn % 3) as u32;
        Some(joke)
    }

    /// A word more behind a fact, with a blank before it. Once in a mission.
    fn aside(&mut self, joke: &'static str) -> String {
        let fits = match self.now.chatter {
            Chatter::All => true,
            Chatter::Some => self.rested() && !self.asides.contains(&joke),
            Chatter::None => false,
        };
        if !fits {
            return String::new();
        }
        self.asides.push(joke);
        self.joked_at = Some(self.now.tick);
        format!(" {joke}")
    }

    /// What one order is answered with. `room`: there is nothing else to say
    /// about it.
    fn answer(&mut self, did: &Did, room: bool) -> String {
        self.again = if self.last == Some(did.deed) { self.again + 1 } else { 0 };
        self.last = Some(did.deed);
        if room
            && self.in_the_mood()
            && let Some(joke) = self.joke_on(did)
        {
            return fill(joke, did);
        }
        self.plain = self.plain.saturating_sub(1);
        self.short_yes(did)
    }

    /// The order as it was understood, and sometimes a word before it.
    fn short_yes(&mut self, did: &Did) -> String {
        let yes = fill("{yes}.", did).replace("!.", "!");
        // "Done" is for what is done by saying it, and news needs neither.
        let (second, last) = match did.deed {
            Deed::Saw | Deed::SawNobody | Deed::ScoutLost | Deed::Charge | Deed::ChargeEarly | Deed::ChargeLate => return yes,
            Deed::PullBackHurt if did.until.is_some() => return yes,
            Deed::Select | Deed::Deselect | Deed::SetGroup | Deed::CallGroup | Deed::Tell | Deed::CancelTraining
            | Deed::Forget | Deed::Stop => ("", "Done. "),
            _ => ("On it. ", "Yes. "),
        };
        self.opening += 1;
        let opening = ["Yes! ", "", second, "", last][self.opening % 5];
        if opening.len() + yes.chars().count() > SHORT { yes } else { format!("{opening}{yes}") }
    }

    fn joke_on(&mut self, did: &Did) -> Option<&'static str> {
        let many = did.who.ids.len();
        let fits = |when: If| match when {
            If::Any => !did.blind,
            If::Blind => did.blind,
            // He names a number only when he sees them all: the goal line knows how many are left.
            If::More => !did.blind && !did.more_foes && did.foes > 0 && many > did.foes,
            If::Fewer => !did.blind && !did.more_foes && many > 1 && did.foes > many,
            If::Alone => !did.blind && many == 1,
            If::Wet => did.place.as_ref().is_some_and(|p| p.wet),
            If::Again => !did.blind && self.again > 0,
            If::All => did.whom.as_deref() == Some("all of them"),
            If::Food => matches!(did.whom.as_deref(), Some("food" | "fish" | "berries")),
        };
        let short = |line: &str| fill(line, did).chars().count() <= LONGEST;
        let all: Vec<(If, &'static str)> = lines(did).iter().copied().filter(|(_, line)| short(line)).collect();
        let of = |kind: &dyn Fn(If) -> bool| -> Vec<&'static str> {
            all.iter().filter(|(when, _)| kind(*when)).map(|(_, line)| *line).collect()
        };
        let mut special = of(&|when| when != If::Any && fits(when));
        special.retain(|line| !self.used.contains(line));
        // A line that fits this very moment is worth more, but not always.
        if !special.is_empty() && (did.blind || self.turn % 3 != 1) {
            return self.choose_joke(&special, many);
        }
        let blind = of(&|when| when == If::Blind);
        let rows = if did.blind && !blind.is_empty() { blind } else { of(&|when| when == If::Any) };
        self.choose_joke(&rows, many)
    }

    /// Behind several orders of `length` letters.
    fn tail(&mut self, length: usize, salt: usize) -> Option<&'static str> {
        if !self.in_the_mood() {
            self.plain = self.plain.saturating_sub(1);
            return None;
        }
        let rows: Vec<&'static str> = TAILS.iter().copied().filter(|t| length + 1 + t.len() <= LONGEST).collect();
        self.choose_joke(&rows, salt)
    }
}

// ---------------------------------------------------------------------------
// Filling a line in
// ---------------------------------------------------------------------------

pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn is_side(place: &str) -> bool {
    Side::ALL.iter().any(|s| s.word() == place || s.on_screen() == place)
}

/// Names that need no "to" in front: "north", "home", "here".
fn bare(place: &str) -> bool {
    is_side(place)
        || ["between ", "in front of ", "behind ", "this side of ", "over "].iter().any(|p| place.starts_with(p))
        || matches!(place, "forward" | "home" | "back" | "here" | "where we started" | "up and down")
}

fn to(place: &str) -> String {
    match place {
        "where we started" => "back to where we started".into(),
        p if bare(p) => p.into(),
        p => format!("to {p}"),
    }
}

pub(super) fn at(place: &str) -> String {
    match place {
        "home" => "at home".into(),
        p if Side::ALL.iter().any(|s| s.word() == p) => format!("in the {p}"),
        p if is_side(p) => format!("over there, {p}"),
        p if bare(p) => p.into(),
        p if p.contains("woods") || p.contains("ruins") => format!("in {p}"),
        p => format!("at {p}"),
    }
}

fn fill(line: &str, did: &Did) -> String {
    let who = &did.who;
    let name = if who.name.is_empty() { "we" } else { &who.name };
    let one = who.one;
    let number = |a: &'static str, b: &'static str| if one { a } else { b };
    // One goes there and comes here.
    let here = did.place.as_ref().is_some_and(|p| p.name == "here");
    let whom = did.whom.clone().unwrap_or_else(|| "them".into());
    let place = did.place.as_ref().map_or("there", |p| p.name.as_str());
    let where_ = if bare(place) { to(place) } else { place.to_string() };
    let mut out = line.to_string();
    for (slot, value) in [
        ("{Who}", capital(name)),
        ("{who}", name.to_string()),
        ("{Whom}", capital(&whom)),
        ("{whom}", whom.clone()),
        ("{Where}", capital(&where_)),
        ("{where}", where_),
        ("{to}", to(place)),
        ("{at}", at(place)),
        ("{on}", did.whom.as_ref().map_or_else(|| at(place), |foe| format!("right on {foe}"))),
        ("{s}", number("s", "").into()),
        ("{es}", number("es", "").into()),
        ("{go}", if here { number("comes", "come") } else { number("goes", "go") }.into()),
        ("{are}", number("is", "are").into()),
        ("{have}", number("has", "have").into()),
        ("{n}", number_word(who.ids.len())),
        ("{foes}", number_word(did.foes)),
        ("{Until}", capital(did.until.as_deref().unwrap_or("then"))),
        ("{until}", did.until.clone().unwrap_or_else(|| "then".into())),
        ("{yes}", yes(did)),
    ] {
        if out.contains(slot) {
            out = out.replace(slot, &value);
        }
    }
    sentences(&out)
}

/// A capital after every full stop, for lines that begin with a number.
fn sentences(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    let mut gap = false;
    for c in text.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.push(c);
            if c.is_alphanumeric() {
                start = false;
            }
        }
        if gap && c == ' ' {
            start = true;
        }
        gap = matches!(c, '.' | '!' | '?');
    }
    out
}

/// "Hissers hold", "when they come: hissers hold".
fn plain_or_later(did: &Did) -> String {
    match &did.until {
        Some(until) if is_later(did) => format!("{until}: {}", plain(did)),
        _ => plain(did),
    }
}

/// An order that stands alone, with what else is worth a word.
fn yes(did: &Did) -> String {
    match did.deed {
        _ if is_later(did) => plain_or_later(did),
        Deed::CancelTraining => format!("{}, the food is back", plain(did)),
        // No foe in sight is worth a word.
        Deed::Attack if did.blind => format!("{}. I only hear them", plain(did)),
        _ => plain(did),
    }
}

/// The order and nothing else, in as few words as it takes: "hissers to Lily
/// Pond", "two workers on fish".
fn plain(did: &Did) -> String {
    let who = if did.who.name.is_empty() { String::new() } else { format!("{} ", did.who.name.trim_start_matches("the ")) };
    let s = if did.who.one { "s" } else { "" };
    let go = match (did.place.as_ref().is_some_and(|p| p.name == "here"), did.who.one) {
        (true, true) => "comes",
        (true, false) => "come",
        (false, true) => "goes",
        (false, false) => "go",
    };
    let whom = did.whom.as_deref().unwrap_or("them");
    let place = did.place.as_ref().map_or("there", |p| p.name.as_str());
    let way = if bare(place) { format!("{go} {}", to(place)) } else { to(place) };
    let until = did.until.as_deref().unwrap_or("until you say stop");
    match did.deed {
        Deed::Attack if did.blind => format!("{who}attack{s} {place}"),
        Deed::Attack | Deed::Focus => match &did.whom {
            Some(whom) => format!("{who}at {whom}"),
            None => format!("{who}attack{s}"),
        },
        Deed::Hunt => format!("{who}hunt{s} {whom}"),
        Deed::Take => format!("{who}take{s} {place}"),
        Deed::Go | Deed::Goal | Deed::Regroup => format!("{who}{way}"),
        Deed::Retreat | Deed::Heal if bare(place) || place == "where we started" => format!("{who}{go} {}", to(place)),
        Deed::Retreat | Deed::Heal => format!("{who}back {way}"),
        Deed::PullBackHurt if did.until.is_some() => format!("{who}hurt, {go} {}", to(place)),
        Deed::PullBackHurt => "whoever is hurt goes home".into(),
        Deed::Hold => format!("{who}hold{s}"),
        Deed::Guard => format!("{who}guard{s} {place}"),
        Deed::Protect => format!("{who}protect{s} {whom}"),
        Deed::Follow => format!("{who}follow{s} {whom}"),
        Deed::Stop => format!("{who}stop{s}"),
        Deed::Forget => "forgotten".into(),
        Deed::Spread => format!("{who}spread{s} out"),
        Deed::Scout => format!("{who}scout{s} {place}"),
        Deed::Flank => format!("{who}{go} around, {}", to(place)),
        Deed::Sneak => format!("{who}sneak{s} {}", to(place)),
        Deed::Strike => format!("{place}, all at once"),
        Deed::Charge => "all there. Everybody in!".into(),
        Deed::ChargeEarly => "they've seen us! Everybody in!".into(),
        Deed::ChargeLate => "the last ones are late. We start without them!".into(),
        Deed::Saw => format!("{who}saw {whom} {}. Coming home", at(place)),
        Deed::SawNobody => format!("{who}saw nobody {}. Coming home", at(place)),
        Deed::ScoutLost => format!("it went quiet {}. Before that: {whom}", at(place)),
        Deed::Patrol => format!("{who}patrol{s}"),
        Deed::Cross => format!("{who}over {place}"),
        Deed::Hide => format!("{who}hide{s} {}", at(place)),
        Deed::Gather => format!("{who}on {whom}"),
        Deed::Build => format!("building {whom}"),
        Deed::Train => format!("training {whom}"),
        Deed::KeepTraining if is_later(did) => format!("training {whom} without end"),
        Deed::KeepTraining => format!("{whom} {until}"),
        Deed::Research => format!("researching {whom}"),
        Deed::Ability => format!("{who}use{s} {whom}"),
        Deed::Trick(id) => {
            let on = if did.place.is_some() { at(place) } else { format!("on {whom}") };
            format!("{who}use{s} {} {on}", words_of_name(&format!("{id:?}")))
        }
        Deed::Rest => format!("{who}rest{s} until all is well"),
        Deed::Lead => format!("{who}{go} in front"),
        Deed::Tell => format!("I count {}", did.whom.as_deref().unwrap_or("nobody")),
        Deed::Select => format!("{who}selected"),
        Deed::Deselect => "nobody selected".into(),
        Deed::SetGroup => format!("group {whom}: {}", who.trim_end()),
        Deed::CallGroup => format!("group {whom}: {}", who.trim_end()),
        Deed::CancelTraining => "training stopped".into(),
        Deed::Rally => format!("new ones report {}", to(place)),
        Deed::Later => format!("{who}ready"),
    }
}

fn why_short(lack: &Lack) -> String {
    match lack {
        Lack::Food { needs, have } => format!("{needs} food each and {have} left"),
        Lack::Gpu { needs, have } => format!("{needs} GPU each and {have} left"),
        Lack::Room { cap, .. } => format!("only {cap} beds"),
        Lack::Workers => "no more builders".into(),
    }
}

// ---------------------------------------------------------------------------
// Answers
// ---------------------------------------------------------------------------

/// What came of an order.
pub fn to_orders(outcome: &Outcome, reading: &Reading, field: &Field, now: Moment, wit: &mut Wit) -> Answer {
    wit.now = now;
    let done: Vec<&Did> = outcome.results.iter().filter_map(|r| r.as_ref().ok()).collect();
    let failed = outcome.results.iter().find_map(|r| r.as_ref().err());
    // What came out otherwise than it was said is enough to read.
    let room = failed.is_none()
        && reading.skipped.is_empty()
        && done.iter().all(|d| d.short.is_none() && d.but.is_none());
    let mut text = match &done[..] {
        [] => {
            let text = match failed {
                Some(cannot) => refusal(cannot, field, wit),
                None => wit.choose(LOST, 0).to_string(),
            };
            return Answer::new(false, text);
        }
        [one] => wit.answer(one, room),
        many => {
            let mut said = plain_or_later(many[0]);
            for (before, did) in many.iter().zip(&many[1..]) {
                let after = did.until.as_deref() == Some("after that");
                // "then hold": the name was just said.
                let same = before.who.ids.len() == did.who.ids.len()
                    && before.who.ids.iter().all(|id| did.who.ids.contains(id));
                said += &match &did.whom {
                    // "Then a nest box", and "a cat tree and a tower".
                    Some(whom) if after && same && matches!(did.deed, Deed::Build | Deed::Train) => format!(", then {whom}"),
                    Some(whom) if did.until.is_none() && before.deed == did.deed && matches!(did.deed, Deed::Build | Deed::Train) => {
                        format!(" and {whom}")
                    }
                    _ if after && same => {
                        let who = Named { name: String::new(), ..did.who.clone() };
                        format!(", then {}", plain(&Did { who, ..(*did).clone() }))
                    }
                    _ if after => format!(", then {}", plain(did)),
                    _ => format!(", {}", plain_or_later(did)),
                };
            }
            let orders = format!("{said}.");
            let tail = if room { wit.tail(orders.chars().count(), many.len()) } else { None };
            sentences(&tail.map_or(orders.clone(), |tail| format!("{orders} {tail}")))
        }
    };
    if let Some((asked, made, lack)) = done.iter().find_map(|d| d.short.as_ref()) {
        text = format!("{text} You said {}; it's {}: {}.", number_word(*asked), number_word(*made), why_short(lack));
        if done.iter().any(|d| d.rest_later) {
            text += " The rest comes when we can pay.";
        }
    }
    for but in done.iter().filter_map(|d| d.but.as_ref()) {
        // Two orders may have the same one.
        if !text.contains(but.as_str()) {
            text = format!("{text} {but}");
        }
    }
    if let Some(cannot) = failed {
        text = format!("{text} But: {}", refusal(cannot, field, wit));
    }
    if let Some(word) = reading.skipped.first() {
        text = format!("{text} (I skipped \"{word}\".)");
    }
    Answer::new(true, text)
}

pub(super) fn join(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A standing order did something by itself.
pub fn to_news(did: &Did, now: Moment, wit: &mut Wit) -> Answer {
    wit.now = now;
    Answer::new(true, wit.answer(did, true))
}

/// Everything that is not an order.
pub fn to_words(said: &Said, text: &str, field: &Field, duties: &Duties, now: Moment, wit: &mut Wit) -> Answer {
    wit.now = now;
    match said {
        Said::Talk(talk) => {
            // One word of it: "I want pizza".
            let rows = TALK.iter().find(|(t, _)| t == talk).map_or(LOST, |(_, rows)| rows);
            Answer::new(true, wit.choose(rows, text.len()).to_string())
        }
        Said::Ask(question) => Answer::new(true, to_question(question, field, duties, wit)),
        Said::Called(who) => {
            let units: Vec<&Unit> = super::act::members(who, field);
            if units.is_empty() {
                return Answer::new(false, with_try("Nobody like that here.", text, field, wit));
            }
            let did = Did::called(name_units(&units, field));
            let line = wit.choose(CALLED, units.len());
            Answer::new(false, with_try(&fill(line, &did), text, field, wit))
        }
        Said::Lost { word } => {
            // "The" and "2" are what a microphone makes of a name; saying them
            // back helps nobody.
            let telling = |w: &&String| w.len() > 3 && !crate::normalize::is_filler(w);
            let line = match word.as_ref().filter(telling) {
                Some(word) if word == "parcel" => "No parcel lies there now. The small map shows the next one.".into(),
                Some(word) => wit.choose(LOST_WORD, 0).replace("{word}", word),
                None => wit.choose(LOST, 0).to_string(),
            };
            Answer::new(false, with_try(&line, text, field, wit))
        }
        Said::Orders(_) => Answer::default(),
    }
}

/// A line and one sentence that would work right now.
fn with_try(line: &str, said: &str, field: &Field, wit: &Wit) -> String {
    match suggest::closest(said, field, wit.turn as usize) {
        Some(example) => format!("{line} Try \"{example}\"."),
        None => line.to_string(),
    }
}

/// "four nuisances and two hissers".
pub fn count_up(units: &[&Unit]) -> String {
    let mut words: Vec<(&str, usize)> = Vec::new();
    for u in units.iter().filter(|u| u.hero.is_none()) {
        match words.iter_mut().find(|(w, _)| *w == u.word()) {
            Some((_, n)) => *n += 1,
            None => words.push((u.word(), 1)),
        }
    }
    let mut parts: Vec<String> =
        units.iter().filter_map(|u| u.hero).map(|h| hero_name(h).to_string()).collect();
    parts.extend(words.iter().map(|(word, n)| {
        format!("{} {}", number_word(*n), if *n == 1 { (*word).to_string() } else { plural(word) })
    }));
    if parts.is_empty() { "nobody".into() } else { join(&parts) }
}

/// What cannot be done and why, and now and then a word more.
fn refusal(cannot: &Cannot, field: &Field, wit: &mut Wit) -> String {
    let mine: Vec<&Unit> = field.mine.iter().collect();
    let we_have = count_up(&mine);
    let mut with = |fact: String, joke: &'static str| fact + &wit.aside(joke);
    match cannot {
        Cannot::Nobody { asked } => {
            with(sentences(&format!("No {asked} here. We have {we_have}.")), "I checked twice.")
        }
        Cannot::NobodyThere => "There's nobody here to tell. Just me.".into(),
        Cannot::NoFoes => with("Nobody to fight.".into(), "I looked under everything."),
        Cannot::NoSuchFoe { asked } => {
            let seen: Vec<&Unit> = field.seen_foes().collect();
            if seen.is_empty() {
                format!("I don't see any {asked}. I don't see anyone. Try \"attack\".")
            } else {
                format!("I don't see any {asked} there. I see {}.", count_up(&seen))
            }
        }
        Cannot::NoSuchPlace { asked } => {
            let near = suggest::places(field);
            let there_is = near.first().map_or(String::new(), |place| format!(" There's {place}."));
            with(format!("No {asked} on my map.{there_is}"), "I drew the map, so.")
        }
        Cannot::UnseenHouse => "I don't know of one over there. Try \"scout their base\".".into(),
        Cannot::NoBridge => with("Nothing to cross here.".into(), "We could lie down and be a bridge. No?"),
        Cannot::NoWorkers => with("We'd need workers for that.".into(), "We have attitude."),
        Cannot::Down { who, stays: true } => format!("{who} stays. Nothing I say will change that."),
        Cannot::Down { who, .. } => format!("{who} is lying down. Somebody has to go and stand there first."),
        Cannot::NoMason => "We don't mend houses. We build new ones.".into(),
        Cannot::OnlyMagpies => with("Only a magpie can pick that up.".into(), "Everybody else just sneezes glitter."),
        Cannot::NotTheirJob { who } => {
            with(format!("Gathering? That's beneath {who}."), "Literally. It's on the ground.")
        }
        Cannot::NothingToGather { what } => with(format!("I don't see {what} on this map."), "I'd have eaten it."),
        Cannot::Lacks { what, lack } => {
            let (bare, what) = (what, capital(what));
            match lack {
                Lack::Food { needs, have } => {
                    with(format!("{what} costs {needs} food. We have {have}."), "I can offer encouragement.")
                }
                Lack::Gpu { needs, have } => {
                    with(format!("{what} costs {needs} GPU. We have {have}."), "I'm not giving you mine.")
                }
                Lack::Room { supply, cap } => {
                    let map = cc_sim::ai::fsm::faction_map(field.faction);
                    format!("No room for {bare}: {supply} of {cap} beds taken. Build a {}.", building_name(map.supply))
                }
                Lack::Workers => with(format!("{what} needs a worker."), "Everyone looked at the floor."),
            }
        }
        Cannot::NobodyTrains { what, can } if can.is_empty() => format!("Nowhere to train {what}. We have {we_have}."),
        Cannot::NobodyTrains { what, can } => {
            let some: Vec<String> = can.iter().take(3).cloned().collect();
            format!("Nobody here trains {what}. I can get you {}.", join(&some))
        }
        Cannot::NotYet { what, needs } => {
            with(format!("No {what} before we research {needs}."), "Rules. I didn't make them.")
        }
        Cannot::NoBuilding { what } => format!("For that we need {what} first."),
        Cannot::NoRoom => with("No room to build there.".into(), "I measured. With a cat."),
        Cannot::NoBuildingHere => "No building on this one. We travel light.".into(),
        Cannot::NoUpgrade => with("There's nothing left to invent there.".into(), "We peaked."),
        Cannot::HaveUpgrade { what } => with(format!("We already have {what}."), "Look how good we look."),
        Cannot::NotReady { what } => with(format!("{} isn't ready yet.", capital(what)), "It's cooling down. Like soup."),
        Cannot::NobodyCan { what, takes: Some(who) } => {
            format!("{} takes {}. We have none.", capital(what), super::act::article(who))
        }
        Cannot::NotTheirTrick { what, whose } => {
            format!("{} is what {} does. Not that one.", capital(what), super::act::article(whose))
        }
        Cannot::NobodyCan { what, .. } => with(format!("Nobody here can do {what}."), "I can't either. I asked myself."),
        Cannot::AlreadyThere { place } => {
            let there = if place == "here" { "here".into() } else { at(place) };
            with(format!("Already {there}!"), "Fastest order I ever carried out.")
        }
        Cannot::NothingToForget => with("Nothing in the queue.".into(), "My conscience is clear."),
        Cannot::NoDoctor => with("Everybody's fine!".into(), "Write that down, it's rare."),
    }
}

// ---------------------------------------------------------------------------
// Questions
// ---------------------------------------------------------------------------

fn to_question(question: &Question, field: &Field, duties: &Duties, wit: &mut Wit) -> String {
    match question {
        Question::CanDo => {
            let tries: Vec<String> =
                suggest::suggest(field, wit.turn as usize).into_iter().take(3).map(|s| format!("\"{s}\"")).collect();
            wit.turn += 1;
            format!("Anything! Say who, what and where. Like {}.", join(&tries))
        }
        Question::WhatNow => {
            let goal = field.goals.first().map(|g| g.trim_end_matches('.').to_string());
            let idea = suggest::suggest(field, wit.turn as usize).into_iter().next();
            wit.turn += 1;
            if let Some(advice) = &field.advice {
                return format!("{advice}.{}", wit.aside("It's mostly your plan."));
            }
            match (goal, idea) {
                (Some(goal), Some(idea)) => format!("The goal: {goal}. I'd start with \"{idea}\"."),
                (Some(goal), None) => format!("The goal: {goal}.{}", wit.aside("I believe in us.")),
                (None, Some(idea)) => format!("I'd try \"{idea}\". But I'd try anything."),
                (None, None) => "Nothing left to do! I'm as surprised as you are.".into(),
            }
        }
        Question::CanMake => format!("{} {}", can_train(field), can_build(field)),
        Question::CanBuild => can_build(field),
        Question::CanTrain => can_train(field),
        Question::CanResearch => can_research(field),
        Question::Costs(about) => costs(about, field),
        Question::HowMany(about) => how_many(about, field, wit),
        Question::WhereIs(about) => where_is(about, field, wit),
        Question::HowAre(about) => how_are(about, field, wit),
        Question::WhatIs(about) => what_is(about, field, wit),
        Question::HowToBeat(about) => how_to_beat(about, field),
        Question::Stores => {
            let p = field.purse;
            let joke = wit.aside("Rich! Relatively.");
            format!("{} food, {} GPU, {} of {} beds taken.{joke}", p.food, p.gpu, p.supply, p.cap)
        }
        Question::Dunno => wit
            .choose(
                &[
                    "Ask me how many, what it costs or what we can build. Not that.",
                    "I don't know. I could make something up. I'd rather not.",
                ],
                0,
            )
            .into(),
        Question::WhoAreYou => wit
            .choose(
                &[
                    "Le Chat! I live in a server rack and say yes to everything.",
                    "Le Chat. Half assistant, half rack, all yes.",
                ],
                0,
            )
            .into(),
        Question::WhatDoing => {
            let wait = waiting(duties.list(), field);
            let waits = |d: &&Duty| {
                matches!(
                    d.job,
                    Job::KeepTraining { .. } | Job::Strike(_)
                        | Job::Then { gate: Gate::Purse { .. } | Gate::Have { .. } | Gate::Stands(_), .. }
                )
            };
            let list: Vec<String> =
                duties.list().filter(|d| !waits(d)).map(|d| describe(d, field)).filter(|d| !d.is_empty()).take(3).collect();
            let doing = if list.is_empty() { String::new() } else { sentences(&format!("{}.", join(&list))) };
            if !(wait.is_empty() && doing.is_empty()) {
                return format!("{wait} {doing}").trim().to_string();
            }
            let busy = field.mine.iter().filter(|u| u.busy).count();
            match busy {
                0 => "Standing around, licking paws. Waiting for you.".into(),
                n => format!("{} of us {} busy. The rest supervise.", capital(&number_word(n)), if n == 1 { "is" } else { "are" }),
            }
        }
    }
}

/// "150 food and 50 GPU".
fn price(food: u32, gpu: u32) -> String {
    match (food, gpu) {
        (0, 0) => "nothing".into(),
        (food, 0) => format!("{food} food"),
        (0, gpu) => format!("{gpu} GPU"),
        (food, gpu) => format!("{food} food and {gpu} GPU"),
    }
}

/// "cat tree 150, server rack 100 and 75 GPU", with what we have behind it.
fn price_list(things: impl Iterator<Item = (String, u32, u32)>, field: &Field) -> String {
    let entry = |(name, food, gpu): (String, u32, u32)| match gpu {
        0 => format!("{name} {food}"),
        gpu => format!("{name} {food} + {gpu} GPU"),
    };
    let list: Vec<String> = things.map(entry).collect();
    format!("{}. We have {} food, {} GPU.", list.join(", "), field.purse.food, field.purse.gpu)
}

fn can_build(field: &Field) -> String {
    if !field.can_build {
        return "No building on this one. We travel light.".into();
    }
    if !field.mine.iter().any(Unit::is_worker) {
        return "Nothing. Nobody here can hold a hammer. Train a worker first.".into();
    }
    let houses = buildings_of(&cc_sim::ai::fsm::faction_map(field.faction)).into_iter().map(|(_, kind)| kind);
    let houses = houses.filter(|kind| !kind.is_hq()).map(|kind| {
        let stats = building_stats(kind);
        (building_name(kind), stats.food_cost, stats.gpu_cost)
    });
    format!("Build: {}", price_list(houses, field))
}

fn can_train(field: &Field) -> String {
    let allowed = |k: &UnitKind| field.trainable.as_ref().is_none_or(|t| t.contains(k));
    let mut kinds: Vec<UnitKind> = Vec::new();
    for house in field.houses.iter().filter(|h| h.mine && h.ready) {
        for kind in building_stats(house.kind).can_produce.iter().filter(|k| allowed(k)) {
            if !kinds.contains(kind) {
                kinds.push(*kind);
            }
        }
    }
    if kinds.is_empty() {
        return "Nobody trains here. What you see is what we have.".into();
    }
    let barracks = cc_sim::ai::fsm::faction_map(field.faction).barracks;
    let stands = field.houses.iter().any(|h| h.mine && h.ready && h.kind == barracks);
    let more = if stands || !field.can_build { String::new() } else { format!(" The fighters want {} first.", super::act::article(&building_name(barracks))) };
    let units = kinds.into_iter().map(|k| (unit_word(k).to_string(), base_stats(k).food_cost, base_stats(k).gpu_cost));
    format!("Train: {}{more}", price_list(units, field))
}

fn can_research(field: &Field) -> String {
    let map = cc_sim::ai::fsm::faction_map(field.faction);
    let left = map.research_upgrades.iter().filter(|u| !field.done.contains(u));
    let list: Vec<(String, u32, u32)> = left
        .map(|u| {
            let cost = upgrade_stats(*u);
            (words_of_name(&format!("{u:?}")), cost.food_cost, cost.gpu_cost)
        })
        .collect();
    if list.is_empty() {
        return "None. We invented everything. We peaked.".into();
    }
    let list = price_list(list.into_iter(), field);
    let lab = building_name(map.research);
    if field.houses.iter().any(|h| h.mine && h.ready && h.kind == map.research) {
        let first = map.research_upgrades.iter().find(|u| !field.done.contains(u));
        let first = first.map_or(String::new(), |u| words_of_name(&format!("{u:?}")));
        format!("Upgrades: {list} Like \"research {first}\".")
    } else if field.houses.iter().any(|h| h.mine && h.kind == map.research) {
        format!("As soon as the {lab} is finished: {list}")
    } else {
        let stats = building_stats(map.research);
        format!("First {}, for {}. Then: {list}", super::act::article(&lab), price(stats.food_cost, stats.gpu_cost))
    }
}

fn costs(about: &About, field: &Field) -> String {
    let mut things: Vec<(String, u32, u32)> = about
        .kinds
        .iter()
        .map(|k| (unit_word(*k).to_string(), base_stats(*k).food_cost, base_stats(*k).gpu_cost))
        .collect();
    if let Some(Spot::House { house, .. }) = &about.spot {
        let kind = match house {
            House::Kind(kind) => *kind,
            role => super::act::my_building(*role, field.faction),
        };
        let stats = building_stats(kind);
        things.push((building_name(kind), stats.food_cost, stats.gpu_cost));
    }
    if things.is_empty() {
        return format!("{} {}", can_train(field), can_build(field));
    }
    let list: Vec<String> = things.into_iter().map(|(name, food, gpu)| format!("{} costs {}", super::act::article(&name), price(food, gpu))).collect();
    sentences(&format!("{}. We have {} food, {} GPU.", join(&list), field.purse.food, field.purse.gpu))
}

fn how_many(about: &About, field: &Field, wit: &mut Wit) -> String {
    if about.theirs {
        let seen: Vec<&Unit> = field.seen_foes().collect();
        let fighters: Vec<UnitKind> = field.met.iter().copied().filter(|k| !k.is_worker()).collect();
        let workers = field.met.len() - fighters.len();
        let (some, more) = (!seen.is_empty(), field.met.len() > seen.len());
        let now = if some { format!("I see {} now.", count_up(&seen)) } else { "None in sight.".into() };
        if field.met.is_empty() && !some {
            return match field.foes.len() {
                0 => format!("Of them? None.{}", wit.aside("I counted twice, it was easy.")),
                _ => "I haven't seen one yet. I hear some. Somebody could go and look.".into(),
            };
        }
        if !more {
            return format!("{now} {}", if field.foes.len() > seen.len() { "And I hear more." } else { "That's all of them. I think." });
        }
        let ago = match field.last_look.unwrap_or(0) {
            0..10 => String::new(),
            s @ 10..90 => format!(", the last one {s} seconds ago"),
            s => format!(", the last one {} minutes ago", (s + 30) / 60),
        };
        let carry = match workers {
            0 => String::new(),
            n => format!(" and {} who only {} things", number_word(n), if n == 1 { "carries" } else { "carry" }),
        };
        let bite = if fighters.is_empty() { "nobody who bites".into() } else { join(&count_kinds(&fighters, 4)) };
        return format!("{now} So far I've met {bite}{carry}{ago}. There may be more.");
    }
    let all: Vec<&Unit> = field.mine.iter().collect();
    let units = about.who.as_ref().map_or(all.clone(), |w| super::act::members(w, field));
    match units.len() {
        0 => format!("None of those. We have {}.", count_up(&all)),
        n => {
            let all = if n == all.len() { format!("{}: ", number_word(n)) } else { String::new() };
            format!("{}.{}", capital(&format!("{all}{}", count_up(&units))), wit.aside("I counted the tails."))
        }
    }
}

fn side_from_us(field: &Field, spot: cc_core::coords::GridPos) -> &'static str {
    center(field.mine.iter().map(|u| u.at)).and_then(|us| Side::of(us, spot)).map_or("right here", Side::word)
}

fn where_is(about: &About, field: &Field, wit: &mut Wit) -> String {
    if !about.theirs
        && let Some(who) = &about.who
    {
        let units = super::act::members(who, field);
        if !units.is_empty() {
            let named = name_units(&units, field);
            let from = field.here.unwrap_or(field.middle());
            let at = center(units.iter().map(|u| u.at)).unwrap_or(from);
            let are = if named.one { "is" } else { "are" };
            if dist2(at, from) <= 25 {
                return sentences(&format!("{} {are} right in front of you.{}", named.name, wit.aside("Wave!")));
            }
            let side = Side::of(from, at).map_or("here", Side::word);
            return sentences(&format!("{} {are} {side} of where you're looking.", named.name));
        }
    }
    if !about.theirs
        && let Some(spot) = &about.spot
        && let Some(place) = super::act::find_spot(spot, field)
    {
        return sentences(&format!("{} is {} of us.", place.name, side_from_us(field, place.at)));
    }
    if !about.theirs
        && let Some(Spot::House { house, .. }) = &about.spot
    {
        let name = super::act::house_name(*house, field.faction);
        return format!("There's no {name} yet. Say \"build a {name}\" and there will be.");
    }
    let seen: Vec<&Unit> = field.seen_foes().collect();
    if !seen.is_empty() {
        let near = center(field.mine.iter().map(|u| u.at)).unwrap_or(field.middle());
        let nearest = seen.iter().min_by_key(|u| dist2(u.at, near)).map_or(near, |u| u.at);
        let joke = wit.aside("Don't wave.");
        return format!("I see {}, {} of us.{joke}", count_up(&seen), side_from_us(field, nearest));
    }
    if let Some(at) = center(field.foes.iter().map(|u| u.at)) {
        let joke = wit.aside("They are... enthusiastic.");
        return format!("Nobody in sight. My sensors say {}.{joke}", side_from_us(field, at));
    }
    "Nowhere! There's nobody. I'm suspicious too.".into()
}

fn how_are(about: &About, field: &Field, wit: &mut Wit) -> String {
    let who = about.who.as_ref().filter(|_| !about.theirs);
    let units = who.map(|w| super::act::members(w, field)).filter(|u| !u.is_empty());
    if let Some([one]) = units.as_deref() {
        let percent = (one.health() * 100.0).round() as i32;
        let name = capital(&name_units(&[one], field).name);
        return match percent {
            95.. => format!("{name} is fine.{}", wit.aside("Annoyingly fine.")),
            50.. => format!("{name} is at {percent} percent and says it's nothing."),
            _ => format!("{name} is at {percent} percent. I'd pull back.{}", wit.aside("I'd say it nicely.")),
        };
    }
    let all: Vec<&Unit> = units.unwrap_or_else(|| field.mine.iter().collect());
    let hurt = all.iter().filter(|u| u.is_hurt()).count();
    let foes = field.seen_foes().count();
    let state = match hurt {
        0 => "nobody badly hurt".to_string(),
        n => format!("{} hurt", number_word(n)),
    };
    let fight = match foes {
        0 => "nobody to fight in sight".to_string(),
        n => format!("{} of them in sight", number_word(n)),
    };
    let joke = wit.aside("I'm calling it good.");
    format!("{} of us, {state}, {fight}.{joke}", capital(&number_word(all.len())))
}

/// What an army is bad at, and who of mine is good for that.
fn how_to_beat(about: &About, field: &Field) -> String {
    let named = about.target.as_ref().and_then(|t| match t.prey {
        Prey::Animal(side) => Some(side),
        Prey::Kind(kind) => faction_of(kind),
        _ => None,
    });
    let met = || field.foes.iter().find_map(|u| faction_of(u.kind));
    let housed = || field.houses.iter().filter(|h| !h.mine).find_map(|h| building_stats(h.kind).can_produce.iter().find_map(|k| faction_of(*k)));
    let (weak, from_afar) = match named.or_else(met).or_else(housed) {
        Some(Faction::SeekersOfTheDeep) => ("Badgers are thick and slow. Shoot from afar, all at one, and bring everybody", true),
        Some(Faction::TheClawed) => ("Mice come by the dozen and break like biscuits. Big ones in front, spitters behind", true),
        Some(Faction::TheMurder) => ("Crows fly over everything and fall fast. Things that shoot bring them down", true),
        Some(Faction::Llama) => ("Raccoons are quick and thin. Stand close together and let them come", false),
        Some(Faction::Croak) => ("Frogs grow back. All on one, then the next. Never by halves", false),
        Some(Faction::CatGpt) => ("Cats do a bit of everything. Bring more of everything", false),
        _ => return "All together, never one by one. That's most of it, honestly.".into(),
    };
    let makers = field.houses.iter().filter(|h| h.mine && h.ready);
    let allowed = |k: &UnitKind| field.trainable.as_ref().is_none_or(|t| t.contains(k));
    let can = makers.flat_map(|h| building_stats(h.kind).can_produce.iter().copied());
    let fighters = can.filter(|k| allowed(k) && !k.is_worker());
    let best = if from_afar {
        fighters.max_by_key(|k| base_stats(*k).range)
    } else {
        fighters.max_by_key(|k| base_stats(*k).health)
    };
    match best {
        Some(kind) => format!("{weak}. {} are good for that.", capital(&plural(unit_word(kind)))),
        None => format!("{weak}."),
    }
}

/// Whether its "until" is what the order waits for, and not how long it lasts.
fn is_later(did: &Did) -> bool {
    did.until.as_ref().is_some_and(|until| match did.deed {
        Deed::PullBackHurt => false,
        Deed::KeepTraining => until.starts_with("when "),
        _ => true,
    })
}

/// One line on a kind of unit.
fn good_at(kind: UnitKind) -> String {
    let stats = base_stats(kind);
    let ranged = stats.range > cc_core::math::Fixed::from_num(1.5);
    let tough = stats.health >= cc_core::math::Fixed::from_num(200);
    let fast = stats.speed >= cc_core::math::Fixed::from_num(0.15);
    let good = match (kind.is_worker(), ranged, tough, fast) {
        (true, ..) => "carries things and builds things. Keep it away from teeth",
        (_, true, true, _) => "big, and it shoots. Be nice to it",
        (_, true, false, _) => "fights from afar. Keep something fat in front of it",
        (_, _, true, _) => "big, slow and proud. Goes in front",
        (_, _, _, true) => "fast and annoying. Goes around",
        _ => "fights up close and doesn't ask why",
    };
    format!("A {}: {good}.", unit_word(kind))
}

/// What a trick does, who has it, and how to ask for it.
fn what_it_does(id: AbilityId, field: &Field) -> String {
    let name = capital(&words_of_name(&format!("{id:?}")));
    let does = match field.explain.and_then(|explain| explain(id)) {
        Some(line) => format!("{name}: {}.", line.trim_end_matches('.')),
        None if ability_def(id).activation == AbilityActivation::Passive => format!("{name}: always on, no button."),
        None => format!("{name}: a trick, and I've never seen it myself."),
    };
    let can: Vec<&Unit> = field.mine.iter().filter(|u| u.abilities.iter().any(|a| a.1 == id)).collect();
    if can.is_empty() {
        let whose = super::lexicon::FACTIONS.iter().flat_map(|f| crate::scene::faction_roster(*f)).find(|k| unit_abilities(*k).contains(&id));
        return whose.map_or(does.clone(), |k| format!("{does} That's for {}. We have none here.", plural(unit_word(k))));
    }
    let who = name_units(&can, field);
    let have = if who.one { "has" } else { "have" };
    let ask = format!("use {}", words_of_name(&format!("{id:?}")));
    let ask = suggest::tricks_of(id, field).filter(|s| suggest::works(s, field)).or_else(|| suggest::works(&ask, field).then_some(ask));
    let ask = ask.map_or(String::new(), |ask| format!(" Like \"{ask}\"."));
    format!("{does} {} {have} it.{ask}", capital(&who.name))
}

fn what_is(about: &About, field: &Field, wit: &mut Wit) -> String {
    if let Some(trick) = about.trick {
        return what_it_does(trick, field);
    }
    let kind = about.target.as_ref().and_then(|t: &Target| match t.prey {
        Prey::Kind(kind) => Some(kind),
        _ => None,
    });
    if let Some(Target { prey: Prey::Hero(hero), .. }) = &about.target {
        return match hero {
            cc_core::hero::HeroId::Kelpie => {
                "Kelpie: otter, taser rod, bad mornings. That's you, by the way.".into()
            }
            hero => format!("{}. One of the big names. Don't lose them.", hero_name(*hero)),
        };
    }
    if about.kinds.len() > 1 {
        let all: Vec<String> = about.kinds.iter().map(|k| good_at(*k)).collect();
        return all.join(" ");
    }
    if let Some(kind) = kind {
        let active = |id: &&AbilityId| ability_def(**id).activation != AbilityActivation::Passive;
        let tricks: Vec<String> =
            unit_abilities(kind).iter().filter(active).map(|id| words_of_name(&format!("{id:?}"))).collect();
        let tricks = if tricks.is_empty() { String::new() } else { format!(" Tricks: {}.", join(&tricks)) };
        return format!("{}{tricks}", good_at(kind));
    }
    if let Some(what) = about.target.as_ref().filter(|t| matches!(t.prey, Prey::Any | Prey::Leader)) {
        let _ = what;
        return how_many(&About { theirs: true, ..About::default() }, field, wit);
    }
    wit.choose(
        &[
            "I'd be making it up. That's more of a Gemineye thing.",
            "No idea! I admit it freely. Ask me to attack it instead.",
        ],
        0,
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_works_becomes_a_button() {
        let lost = Answer::new(false, "\"flibber\"? Nobody knew. Try \"kill the big one\".");
        assert_eq!(lost.examples, ["kill the big one"]);
        let help = Answer::new(true, "Say who. Like \"hold\", \"attack!\" and \"fall back!\".");
        assert_eq!(help.examples, ["hold", "attack!", "fall back!"]);
        assert!(Answer::new(true, "The word is \"hiss\".").examples.is_empty());
    }
}
