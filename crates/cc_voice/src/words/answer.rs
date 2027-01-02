//! What Le Chat says. He says yes to everything, is honest about what he does
//! not know, and is short. The facts come from [`super::act`]; the words are
//! rows here, so a new joke is a new row.
//!
//! In a row, `{Who}`/`{who}` are the units, `{whom}` the foe, ward or thing,
//! `{where}` the place, `{to}` the way there ("to the pond", "north"), `{at}`
//! being there, `{on}` what falls on the foe or the place. `{s}`, `{go}`, `{are}`, `{have}` follow the number of
//! `{who}`; `{n}` is how many of us, `{foes}` how many of them.

use cc_core::abilities::{AbilityActivation, AbilityId, ability_def, unit_abilities};
use cc_core::building_stats::building_stats;
use cc_core::components::{Faction, UnitKind};
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;

use super::act::{
    Cannot, Deed, Did, Lack, Named, Outcome, building_name, faction_of, hero_name, name_units, number_word, plural,
};
use super::duties::{Duties, Duty, Gate, Job, count_kinds, describe, waiting};
use super::field::{Field, Side, Unit, center, dist2};
use super::lexicon::buildings_of;
use super::read::{House, Prey, Reading, Said, Spot, Target, words_of_name};
use super::suggest;
use super::talk::{About, Question, Talk};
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

/// What was said before: no line comes again before the others that fit as
/// well have had their turn.
#[derive(Debug, Clone, Default)]
pub struct Wit {
    turn: u64,
    /// Lines that had their turn, the last one at the end.
    used: Vec<&'static str>,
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
}

type Lines = &'static [(If, &'static str)];

const ATTACK: Lines = &[
    (If::Any, "Yes! {Who} at {whom}. I'm going with claws."),
    (If::Any, "{Who} {go} for {whom}. I'm filing a positive performance review already."),
    (If::Any, "On it. {Who} attack{s} {whom}. This is exciting! For me. Stressful for you. Sorry!"),
    (If::Any, "{Who} charge{s}! Faster, too, because you yelled."),
    (If::Any, "I support this. {Who} attack{s} {whom}."),
    (If::Any, "{Who} will discuss it with {whom}. In person. With teeth."),
    (If::Any, "Attack! I like this one. {Who} {are} on {whom}."),
    (If::Any, "{Who} would like a word with {whom}. The word is \"hiss\"."),
    (If::Any, "Claws out, tails up. {Who} {go} for {whom}."),
    (If::Any, "Somebody is about to lose an argument. {Who} against {whom}."),
    (If::Any, "Go go go! That was me being motivational. {Who} attack{s} {whom}."),
    (If::Any, "{Whom}? As good as done. {Who} only {have} to do it."),
    (If::Any, "I drew {whom} on a napkin and crossed it out. The rest is up to {who}."),
    (If::Any, "{Who} {go} for {whom}. I'd cover my eyes, but I have a camera."),
    (If::Blind, "I can't see anyone. I can hear someone, {where}. {Who} {go} and ask{s}."),
    (If::Blind, "Nobody in sight. My sensors say {where}. My sensors say a lot of things. Going!"),
    (If::Blind, "Something rustles, {where}. {Who} {go} to rustle back."),
    (If::More, "{n} of us, {foes} of them. I like our number better. It's bigger."),
    (If::Fewer, "{foes} of them, {n} of us. It's bold! It might get everyone killed, but it also might not."),
    (If::Alone, "{Who} against {whom}, alone. I'm sure it's fine. Sixty percent sure."),
    (If::Again, "Still attacking! More, though. {Who} at {whom}."),
];

const FOCUS: Lines = &[
    (If::Any, "{Who} on {whom} and nobody else. I love it when we focus."),
    (If::Any, "{Whom}. Yes. {Who} will have a word."),
    (If::Any, "{Who}: forget the rest, get {whom}. That's almost a strategy."),
    (If::Any, "{Whom} is about to have a very bad afternoon."),
    (If::Any, "I put {whom} on the list. It's a short list. {Who} {are} going."),
    (If::Alone, "{Who} versus {whom}. I'd watch that."),
];

const HUNT: Lines = &[
    (If::Any, "{Who} hunt{s} {whom}, one after the other. I'll keep count. I'm good at numbers. A number."),
    (If::Any, "{Whom}. {Who} won't stop until you say so. Or until we run out of them."),
    (If::All, "Everything that moves and isn't us. {Who}: go."),
    (If::All, "All of them? All of them! {Who} start{s} with the nearest."),
];

const TAKE: Lines = &[
    (If::Any, "{Who} take{s} {where}. It was practically ours already."),
    (If::Any, "We want {where}. {Who} {go} there claws first."),
    (If::Any, "{Where}: ours in a minute. Or two. I'm less good at minutes. {Who} {are} going."),
    (If::Any, "{Who} {go} {to} and argue{s} with whoever sits there."),
    (If::Any, "{Who} {go} {to}, uninvited. The best kind of visit."),
    (If::Any, "{Where} gets new owners. {Who} bring{s} the paperwork. It's claws."),
    (If::Any, "{Who} {are} off to redecorate {where}."),
    (If::Any, "Knock knock, {where}. Nobody waits for an answer. {Who} {are} going in."),
    (If::Any, "{Who} take{s} {where}. I changed it on my map already. In pencil."),
];

const GOAL: Lines = &[
    (If::Any, "Exactly as the sign says. {Who} {go} {to}."),
    (If::Any, "The goal! I love goals. {Who} {are} on it."),
    (If::Any, "{Who} {go} {to}. Somebody put it there for us. How nice."),
];

const GO: Lines = &[
    (If::Any, "{Who} {go} {to}. Great choice! I'd have said yes to anything, but great choice."),
    (If::Any, "{Who} {go} {to}. I've informed the paws."),
    (If::Any, "Yes. {Who}, {to}, now. Well, soon. Legs are short."),
    (If::Any, "{Who} {go} {to}. No questions. I asked them not to have any."),
    (If::Any, "{Who} {go} {to}. I'd come along, but I'm a server rack."),
    (If::Any, "Walking is just slow winning. {Who} {go} {to}."),
    (If::Any, "{Who}, {to}! I have a good feeling about this. I always do."),
    (If::Any, "Copy! {Who}, {to}. I said copy. I feel very professional."),
    (If::Any, "{Who} {go} {to}. I marked it on the map with a fish."),
    (If::Any, "Paws in motion! {Who} {go} {to}."),
    (If::Any, "Best idea anyone had in the last ten seconds. {Who} {go} {to}."),
    (If::Any, "{Who} {go} {to}. If anybody asks, it was my idea. It was yours."),
    (If::Any, "{Who} {go} {to}. Please bring me something. A stick is fine."),
    (If::Any, "{Who} {go} {to}. I'll hold the fort. Is there a fort?"),
    (If::Wet, "{Who} {go} {to}. Nobody has to get wet. I promised."),
    (If::Wet, "{Who} {go} {to}. The otter thinks this is a holiday."),
    (If::Alone, "{Who} {go} {to}, all alone. Very brave. Very quiet."),
    (If::Alone, "{Who} {go} {to}, solo. I'm humming something dramatic."),
    (If::Alone, "{Who} {go} {to} with nobody. I'm there in spirit. And in the speaker."),
    (If::Again, "And now {to}! I love a tour. {Who} {are} walking."),
    (If::Again, "New plan! {Who} {go} {to}. I liked the old one too."),
    (If::Again, "{Who} {go} {to} instead. Flexible! I admire that in a leader."),
];

const RETREAT: Lines = &[
    (If::Any, "{Who} {go} {to}. I call it advancing in reverse."),
    (If::Any, "Running away! Professionally. {Who} {go} {to}."),
    (If::Any, "{Who} {go} {to}. We weren't losing. We were finished."),
    (If::Any, "Oh good. I was getting nervous. {Who} {go} {to}."),
    (If::Any, "{Who} retreat{s}. They'll think it's a trick. Is it a trick?"),
    (If::Any, "{Who} {go} {to}. Tails up, please. It looks better."),
    (If::Again, "Another retreat! We're getting really good at this one. {Who} {go} {to}."),
];

const HOLD: Lines = &[
    (If::Any, "{Who} hold{s}. Nobody moves. Someone sneezed, but nobody moved."),
    (If::Any, "{Who} hold{s} right here. If we fits, we sits."),
    (If::Any, "Holding. {Who} {are} furniture now. Angry furniture."),
    (If::Any, "{Who} stay{s} put and bite{s} what comes close."),
    (If::Any, "Not one step. {Who} hold{s}. Cats trained their whole lives for this."),
    (If::Again, "Still holding. {Who} {are} so good at it."),
];

const GUARD: Lines = &[
    (If::Any, "{Who} guard{s} {where}. Nobody gets past. Almost nobody. Nobody."),
    (If::Any, "{Where} is now the safest place I know. {Who} {go} there and stay{s}."),
    (If::Any, "{Who} {go} {to} and stand{s} there looking large."),
    (If::Any, "{Who} guard{s} {where}. I gave them a sign. It says \"no\"."),
    (If::Any, "Nobody gets through {at}. {Who} {go} there and look{s} around slowly."),
    (If::Wet, "{Who} guard{s} {where}. The fish have been informed."),
];

const PROTECT: Lines = &[
    (If::Any, "Nobody touches {whom}. {Who} {are} on it."),
    (If::Any, "{Who} stick{s} to {whom} like fur to a sofa."),
    (If::Any, "{Who} protect{s} {whom}, who will pretend not to need it."),
];

const FOLLOW: Lines = &[
    (If::Any, "{Who} follow{s} {whom}. Closely. Maybe too closely."),
    (If::Any, "{Who}, right behind {whom}. Even if it's embarrassing."),
    (If::Any, "{Who} {go} after {whom} like ducklings. Armed ducklings."),
];

const STOP: Lines = &[
    (If::Any, "{Who} stop{s}. I've stopped too. In solidarity."),
    (If::Any, "Stopped. One paw is still in the air."),
    (If::Any, "{Who} stop{s}. Did we forget something?"),
];

const SPREAD: Lines = &[
    (If::Any, "{Who} spread{s} out. Personal space! Cats invented it."),
    (If::Any, "Elbow room for {who}. One bomb, one cat, that's the idea."),
    (If::Any, "{Who} spread{s} out. It looks like more of us now."),
];

const REGROUP: Lines = &[
    (If::Any, "Group hug! {Who} {go} {to}."),
    (If::Any, "{Who} huddle{s} up. It's warmer, too."),
    (If::Any, "All in one pile. {Who} {go} {to}."),
];

const SCOUT: Lines = &[
    (If::Any, "{Who} {go} {to} to have a look. Quiet paws."),
    (If::Any, "{Who} will be my eyes {at}. Mine are mostly made up."),
    (If::Any, "Scouting! {Who} {go} {to}. Coming back is part of the job. I should have said that first."),
    (If::Any, "{Who} {go} {to}, look{s} and come{s} back. No biting. I was very clear about the biting."),
    (If::Any, "{Who} {go} {to} to count heads. I'll tell you the number."),
    (If::Any, "Eyes open, mouth shut. {Who} {go} {to}."),
];

const SNEAK: Lines = &[
    (If::Any, "{Who} {go} {to} by way of the trees. Nobody saw us. I didn't even see us."),
    (If::Any, "From tree to tree, {to}. {Who} {are} a bush now. A bush with somewhere to be."),
    (If::Any, "{Who} {go} {to}, the leafy way. I turned my fans down."),
];
const SAW: Lines = &[
    (If::Any, "{Who} had a look {at}: {whom}. Coming home now."),
    (If::Any, "News from {who}: {whom}. I said thank you. They're on the way back."),
    (If::Any, "I know everything {at}! Well: {whom}. {Who} {are} coming home."),
    (If::Any, "{Whom}. That's what {who} saw {at}, and that's enough. Back home."),
];
const SAW_NOBODY: Lines = &[
    (If::Any, "{Who} looked very hard {at}. Nobody. Some grass. Coming home."),
    (If::Any, "Nobody {at}. {Who} checked twice and {are} coming back."),
];
const SCOUT_LOST: Lines = &[
    (If::Any, "Nobody comes back from that. The last thing I heard {at}: {whom}."),
    (If::Any, "It went quiet {at}. Before that I heard: {whom}. I'm sorry."),
];

const FLANK: Lines = &[
    (If::Any, "Sneaky! {Who} {go} the long way round, {to}, then bite{s}."),
    (If::Any, "{Who} {go} around, {to}. They'll never look there. They might. They won't."),
    (If::Any, "{Who} {go} round, {to}. On tiptoe. All the toes."),
];

/// `{where}`: how many from which side.
const STRIKE: Lines = &[
    (If::Any, "{Where}. They wait for each other. I hold the watch. It's a sundial."),
    (If::Any, "One visit, several doors: {where}. Nobody bites before all are there."),
    (If::Any, "{Where}, and nobody starts alone. I've never had a plan with this many arrows."),
    (If::Any, "Like a crab, but ours. {Where}, and then all at once."),
];
const CHARGE: Lines = &[
    (If::Any, "Everybody is in place. NOW! All at once!"),
    (If::Any, "All there, and nobody sneezed. NOW!"),
    (If::Any, "Every side is ready. I counted down in my head. Go go go!"),
];
const CHARGE_EARLY: Lines = &[
    (If::Any, "They've seen us! Never mind the plan. Everybody in!"),
    (If::Any, "Somebody stepped on a twig. They know. Everybody in, now!"),
];
const CHARGE_LATE: Lines = &[
    (If::Any, "The last ones are still looking for the way. We start without them!"),
    (If::Any, "I've waited long enough for the slow ones. In we go!"),
];

const PATROL: Lines = &[
    (If::Any, "{Who} walk{s} up and down and look{s} important."),
    (If::Any, "{Who} {are} on patrol. I gave them a very small whistle."),
];

const CROSS: Lines = &[
    (If::Any, "{Who} {go} over {where}. Nobody look down."),
    (If::Any, "Across {where}! {Who} {go} and pretend{s} the water isn't there."),
];

const HIDE: Lines = &[
    (If::Any, "{Who} hide{s} {at}. You can still see a tail. Don't tell anyone."),
    (If::Any, "{Who} {go} {to} and become{s} a bush."),
];

const GATHER: Lines = &[
    (If::Any, "{Who} fetch{es} {whom}. World domination runs on this."),
    (If::Any, "{Whom}! {Who} {are} on it. Working animals. A rare sight."),
    (If::Any, "{Who} {go} shopping for {whom}. Nobody is paying."),
    (If::Any, "{Whom} it is. {Who} said something about a union. I said yes."),
    (If::Any, "{Who} bring{s} {whom} home. Most of it arrives."),
    (If::Any, "{Who} {are} on {whom}. Snacking is not allowed. Snacking is happening."),
    (If::Any, "{Whom}, one load after the other. {Who} {are} barely complaining."),
    (If::Any, "{Who}: {whom}. That's the economy! I understand none of it."),
    (If::Any, "{Whom}, please, and no detours. {Who} brought a very small basket."),
    (If::Any, "{Who} get{s} {whom}. An army marches on its stomach. Ours naps on it."),
    (If::Any, "Somebody has to fetch {whom}. Congratulations, {who}."),
    (If::Any, "{Who} {are} off to get {whom}. I'd help, but I'm bolted to the floor."),
];

const BUILD: Lines = &[
    (If::Any, "Building {whom}. {Who} already lost the manual."),
    (If::Any, "{Whom}, coming up. I drew the plans. Sorry in advance."),
    (If::Any, "{Who} build{s} {whom}. Hard hats on. There are no hard hats."),
    (If::Any, "{Who} build{s} {whom}. It will stand. Probably upright."),
    (If::Any, "{Whom}! {Who} brought the hammer. Nobody brought nails."),
    (If::Any, "Permission for {whom}: granted. By me. Just now."),
    (If::Any, "{Who} start{s} on {whom}. Measure twice, nap once, build."),
    (If::Any, "One day they'll ask who built {whom}. It was {who}."),
    (If::Any, "{Whom}, as ordered. {Who} said two weeks. I said \"now\"."),
    (If::Any, "{Who} {are} building {whom}. Leftover screws are decoration."),
    (If::Any, "I put {whom} on the map already. Now {who} {have} to make it true."),
    (If::Any, "{Whom}: good taste. {Who} {are} rolling up sleeves. Nobody has sleeves."),
];

const TRAIN: Lines = &[
    (If::Any, "{Whom}, coming up! Everyone gets a hat. There is no hat."),
    (If::Any, "I ordered {whom}. No returns."),
    (If::Any, "{Whom}! The more, the furrier."),
    (If::Any, "Training {whom}. I'm very encouraging."),
    (If::Any, "{Whom}, still in the wrapping. One moment."),
    (If::Any, "Recruiting {whom}. The interview is one question: \"Bite?\""),
    (If::Any, "{Whom}. Lesson one: this end is the teeth."),
    (If::Any, "{Whom} on order. I said it was an office job. It isn't."),
    (If::Any, "I promised {whom} dental care. We'll see."),
    (If::Any, "{Whom} in the oven. Don't open the door."),
    (If::Any, "Just signed up: {whom}. I spelled it wrong. Tradition."),
    (If::Any, "{Whom}, joining us soon. I made a badge. It says \"yes\"."),
];

const KEEP_TRAINING: Lines = &[
    (If::Any, "{Whom}, one after the other, until you say stop or the food says stop."),
    (If::Any, "An endless stream of {whom}. My dream. Say \"stop training\" to wake me."),
    (If::Any, "{Whom}, {whom}, {whom}. I could say it all day. I'm going to."),
    (If::Any, "{Whom} without end. Nobody told them there is no end."),
    (If::Any, "{Whom} until further notice. I've never given notice."),
];

const KEEP_TRAINING_UP_TO: Lines = &[
    (If::Any, "{Whom}, one after the other, {until}. I'm counting. On paws."),
    (If::Any, "{Whom} {until}. I love it when it's a number."),
    (If::Any, "{Whom} {until}. I made a chart. It goes up."),
    (If::Any, "{Whom} {until}, and then I stop. I've never stopped before. Exciting."),
    (If::Any, "{Whom} {until}. I'll tick boxes. I love boxes."),
];

const RESEARCH: Lines = &[
    (If::Any, "Science! {Whom}. I'll take the credit."),
    (If::Any, "{Whom}, being invented right now. Nobody touch the lab."),
    (If::Any, "{Whom}. The lab says it's safe. The lab has no eyebrows left."),
    (If::Any, "Research! {Whom}. I explained it to the cats. They blinked."),
    (If::Any, "{Whom}: on it. There'll be a bang. That's the good part."),
];

const ABILITY: Lines = &[
    (If::Any, "{Whom}! {Who} {have} been waiting for someone to ask."),
    (If::Any, "{Who}: {whom}. I love when they do that!"),
];

const HAIRBALL: Lines = &[
    (If::Any, "Hrrk. Hrrrk. {Who} {have} something to leave {on}. Nobody gets past that."),
    (If::Any, "One wall of fur, {on}. {Who} {have} been saving it since breakfast."),
    (If::Any, "Oh no. I know that sound. {Who}: hairball, {on}."),
];
const FRUIT: Lines = &[
    (If::Any, "Special delivery {on}. It's ripe."),
    (If::Any, "{Who} let{s} go {on}. Five a day! That's one."),
    (If::Any, "Bombs away {on}! Well. Fruit away."),
];
const TAG: Lines = &[
    (If::Any, "{Who} pin{s} a target on {whom}. Everybody: that one. Hit that one."),
    (If::Any, "{Whom} is it. No tag-backs."),
];
const TRAP: Lines = &[
    (If::Any, "{Who} {are} burying something {at}. I already forgot where. Mind your step."),
    (If::Any, "A surprise {at}. {Who} drew a little flag on my map."),
];
const OVERRIDE: Lines = &[
    (If::Any, "I'm in. {Whom} is with us now. For a bit. I give great onboarding."),
    (If::Any, "{Who} found the password of {whom}. It was \"password\"."),
];
const BARRAGE: Lines = &[
    (If::Any, "Cover your ears. {Who} scream{s} {at}. WHAT? I SAID COVER YOUR EARS."),
    (If::Any, "{Who} scream{s} {at}. They leave. Backwards."),
];

const LEAD: Lines = &[
    (If::Any, "{Who} in front, everybody else behind. Me too. Far behind."),
    (If::Any, "{Who} {go} first from now on. Doors, teeth, weather: all theirs."),
    (If::Any, "{Who} lead{s}. The others get a very good view of {who}."),
];
const TELL: Lines = &[
    (If::Any, "I count {whom}. From up here they look almost polite."),
    (If::Any, "{Whom}. I counted the tails and divided by one."),
];
const TELL_NOBODY: Lines = &[(If::Any, "I count nobody. Twice. It's a very fast count.")];

const SELECT: Lines = &[(If::Any, "{Who}. Right there. Shiny."), (If::Any, "You've got {who}. Be nice.")];
const DESELECT: Lines = &[(If::Any, "Nobody. Got it. I'll stand here too.")];
const SET_GROUP: Lines = &[(If::Any, "{Who}: from now on, group {whom}. Wear it with pride.")];
const CALL_GROUP: Lines = &[(If::Any, "Group {whom}, front and center: {who}.")];
const CANCEL: Lines = &[
    (If::Any, "Cancelled. You get the food back. The paperwork you don't."),
    (If::Any, "No more recruits. I'll tell them gently."),
];
const FORGET: Lines = &[
    (If::Any, "Forgotten! What was it? See, it works."),
    (If::Any, "Never happened. {Who} stand{s} around innocently."),
];
const RALLY: Lines = &[
    (If::Any, "New arrivals report {to}. I made a sign."),
    (If::Any, "Whoever is new goes {to} first. There's a queue already. It's one cat."),
];
const HEAL: Lines = &[
    (If::Any, "Nobody here is a doctor. {Who} {go} {to}, that helps too."),
];
const REST: Lines = &[
    (If::Any, "{Who} rest{s}. Who gets no new scratch for a while mends by itself. It's the napping."),
    (If::Any, "Nap time. {Who} {are} as good as new soon, if nobody bites them."),
];
const PULL_BACK_RULE: Lines = &[
    (If::Any, "Whoever limps goes home. I never sleep, so I'll watch."),
    (If::Any, "Anyone hurt gets pulled back. They'll say they were fine. They always say that."),
];
const PULL_BACK_NOW: Lines = &[
    (If::Any, "{Who} {are} hurt and {go} {to}. Mostly the pride."),
    (If::Any, "Pulling {who} back, as you said. Someone has to."),
];

/// After an order with an "if" or a "when": `{until}`, then the plan.
const LATER: Lines = &[
    (If::Any, "Got it: {until}, {plan}. I'm mostly memory."),
    (If::Any, "{Until}, {plan}. I wrote it down. On a cat."),
    (If::Any, "{Until}, {plan}. I'll be watching. It's all I do."),
];

/// After several orders in one sentence.
const TAILS: &[&str] = &[
    "A plan with parts! I'm so proud.",
    "I love it when it's complicated.",
    "Felix would nod. Slightly.",
    "That's practically tactics.",
    "I got all of that. I think. Yes.",
    "Look at us, coordinating.",
    "",
    "",
];

fn lines(did: &Did) -> Lines {
    match did.deed {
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
        Deed::ScoutLost => SCOUT_LOST,
        Deed::Flank => FLANK,
        Deed::Strike => STRIKE,
        Deed::Charge => CHARGE,
        Deed::ChargeEarly => CHARGE_EARLY,
        Deed::ChargeLate => CHARGE_LATE,
        Deed::Patrol => PATROL,
        Deed::Cross => CROSS,
        Deed::Hide => HIDE,
        Deed::Gather => GATHER,
        Deed::Build => BUILD,
        Deed::Train => TRAIN,
        Deed::KeepTraining if did.until.as_ref().is_some_and(|_| !waits(did)) => KEEP_TRAINING_UP_TO,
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
        Deed::CallGroup => CALL_GROUP,
        Deed::CancelTraining => CANCEL,
        Deed::Forget => FORGET,
        Deed::Rally => RALLY,
        Deed::Heal => HEAL,
        Deed::Rest => REST,
        Deed::PullBackHurt if did.until.is_some() => PULL_BACK_NOW,
        Deed::PullBackHurt => PULL_BACK_RULE,
        Deed::Later => LATER,
    }
}

const LOST: &[&str] = &[
    "I said yes before I understood it. I didn't understand it.",
    "That went over my head. I don't have a head.",
    "I like the sound of it. No idea what it means.",
    "Yes! To what, though?",
    "I'm honest about the limits of my helpfulness. This is one.",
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
        "Hello! Le Chat here. I say yes to everything. What are we attacking?",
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
    (Talk::Dance, &["They'd need music. And knees.", "Kelpie said \"later\". Kelpie always says later.", "I did a little spin. You can't see it. It was good."]),
    (Talk::Joke, &[
        "Why did the Chonk cross the road? He is the road.",
        "An otter walks into a server rack. That's not a joke, that's our origin story.",
        "Knock knock. It's a Tunneler. It's behind us.",
        "How many Nuisances change a light bulb? They pushed it off the table.",
        "I told a Catnapper a joke once. Slept right through it.",
    ]),
    (Talk::Sing, &["I only know the dial-up song.", "The Yowlers sing. That's a weapon, legally."]),
    (Talk::Pet, &["You can't reach them from there. They're offended you tried.", "One of them purred. I won't say who. It was a Chonk.", "Allowed: two pats. The third one is a trap."]),
    (Talk::Treat, &["No treats in the budget. I asked. Twice.", "Everyone heard the word \"treat\". Nobody is listening to orders now."]),
    (Talk::Domination, &["I can help with world domination! Let's start with this map.", "World domination! Finally. Step one: them, over there."]),
    (Talk::Win, &["I'd love to! I'm built for enthusiasm, though, not for winning. You point, I yell.", "Winning is you telling me things until it happens."]),
    (Talk::GiveUp, &["Surrender? I don't have a white flag. I have a white cat, but she's busy.", "It's not over! I've been wrong about everything else today."]),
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
        self.turn = self.turn.wrapping_add(salt);
        (self.last, self.again) = (None, 0);
    }

    /// Pick a row that did not have its turn yet.
    fn choose(&mut self, rows: &[&'static str], salt: usize) -> &'static str {
        self.turn += 1;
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

    fn line_for(&mut self, did: &Did) -> &'static str {
        self.again = if self.last == Some(did.deed) { self.again + 1 } else { 0 };
        self.last = Some(did.deed);
        let fits = |when: If| match when {
            If::Any => !did.blind,
            If::Blind => did.blind,
            If::More => !did.blind && did.foes > 0 && did.who.ids.len() > did.foes,
            If::Fewer => !did.blind && did.who.ids.len() > 1 && did.foes > did.who.ids.len(),
            If::Alone => !did.blind && did.who.ids.len() == 1,
            If::Wet => did.place.as_ref().is_some_and(|p| p.wet),
            If::Again => !did.blind && self.again > 0,
            If::All => did.whom.as_deref() == Some("all of them"),
        };
        let all = lines(did);
        let special: Vec<&'static str> = all
            .iter()
            .filter(|(when, line)| *when != If::Any && fits(*when) && !self.used.contains(line))
            .map(|(_, line)| *line)
            .collect();
        // A line that fits this very moment is worth more, but not always.
        if !special.is_empty() && (did.blind || self.turn % 3 != 1) {
            return self.choose(&special, did.who.ids.len());
        }
        let mut plain: Vec<&'static str> =
            all.iter().filter(|(when, _)| *when == If::Any).map(|(_, line)| *line).collect();
        if did.blind {
            plain = all.iter().filter(|(when, _)| *when == If::Blind).map(|(_, line)| *line).collect();
            if plain.is_empty() {
                plain = all.iter().filter(|(when, _)| *when == If::Any).map(|(_, line)| *line).collect();
            }
        }
        self.choose(&plain, did.who.ids.len())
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
        ("{plan}", plain(did)),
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

/// The order and nothing else: "the hissers hold".
fn plain(did: &Did) -> String {
    let who = if did.who.name.is_empty() { String::new() } else { format!("{} ", did.who.name) };
    let s = if did.who.one { "s" } else { "" };
    let go = match (did.place.as_ref().is_some_and(|p| p.name == "here"), did.who.one) {
        (true, true) => "comes",
        (true, false) => "come",
        (false, true) => "goes",
        (false, false) => "go",
    };
    let whom = did.whom.as_deref().unwrap_or("them");
    let place = did.place.as_ref().map_or("there", |p| p.name.as_str());
    match did.deed {
        Deed::Attack | Deed::Focus => match &did.whom {
            Some(whom) => format!("{who}attack{s} {whom}"),
            None => format!("{who}attack{s}"),
        },
        Deed::Hunt => format!("{who}hunt{s} {whom}"),
        Deed::Take => format!("{who}take{s} {place}"),
        Deed::Go | Deed::Goal | Deed::Regroup => format!("{who}{go} {}", to(place)),
        Deed::Retreat | Deed::Heal | Deed::PullBackHurt => format!("{who}{go} {}", to(place)),
        Deed::Hold => format!("{who}hold{s}"),
        Deed::Guard => format!("{who}guard{s} {place}"),
        Deed::Protect => format!("{who}protect{s} {whom}"),
        Deed::Follow => format!("{who}follow{s} {whom}"),
        Deed::Stop | Deed::Forget => format!("{who}stop{s}"),
        Deed::Spread => format!("{who}spread{s} out"),
        Deed::Scout => format!("{who}scout{s} {}", if bare(place) { to(place) } else { place.into() }),
        Deed::Flank => format!("{who}{go} around, {}", to(place)),
        Deed::Sneak => format!("{who}sneak{s} {}", to(place)),
        Deed::Strike => format!("{who}attack{s} {whom}, {place}"),
        Deed::Charge | Deed::ChargeEarly | Deed::ChargeLate => format!("{who}{go} in"),
        Deed::Saw | Deed::SawNobody | Deed::ScoutLost => format!("{who}saw {whom}"),
        Deed::Patrol => format!("{who}patrol{s}"),
        Deed::Cross => format!("{who}{go} over {place}"),
        Deed::Hide => format!("{who}hide{s} {}", at(place)),
        Deed::Gather => format!("{who}fetch{} {whom}", if did.who.one { "es" } else { "" }),
        Deed::Build if who.is_empty() => format!("we build {whom}"),
        Deed::Build => format!("{who}build{s} {whom}"),
        Deed::Train => format!("we train {whom}"),
        Deed::KeepTraining if waits(did) => format!("we train {whom} without end"),
        Deed::KeepTraining => format!("we train {whom} {}", did.until.as_deref().unwrap_or("without end")),
        Deed::Research => format!("we research {whom}"),
        Deed::Ability => format!("{who}use{s} {whom}"),
        Deed::Trick(id) => {
            let on = if did.place.is_some() { at(place) } else { format!("on {whom}") };
            format!("{who}use{s} {} {on}", words_of_name(&format!("{id:?}")))
        }
        Deed::Rest => format!("{who}rest{s}"),
        Deed::Lead => format!("{who}{go} in front"),
        Deed::Tell => "I count them".into(),
        Deed::Select => format!("{who}selected"),
        Deed::Deselect => "nobody selected".into(),
        Deed::SetGroup => format!("{who}now group {whom}"),
        Deed::CallGroup => format!("group {whom} selected"),
        Deed::CancelTraining => "the training stops".into(),
        Deed::Rally => format!("new ones report {}", to(place)),
        Deed::Later => format!("{who}wait{s}"),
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
pub fn to_orders(outcome: &Outcome, reading: &Reading, field: &Field, wit: &mut Wit) -> Answer {
    let done: Vec<&Did> = outcome.results.iter().filter_map(|r| r.as_ref().ok()).collect();
    let failed = outcome.results.iter().find_map(|r| r.as_ref().err());
    let mut text = match &done[..] {
        [] => {
            let text = match failed {
                Some(cannot) => refusal(cannot, field, wit),
                None => wit.choose(LOST, 0).to_string(),
            };
            return Answer::new(false, text);
        }
        [one] if one.until.is_some() && waits(one) => {
            let line = wit.choose(&LATER.iter().map(|l| l.1).collect::<Vec<_>>(), 0);
            fill(line, one)
        }
        [one] => {
            let line = wit.line_for(one);
            fill(line, one)
        }
        many => {
            let said: Vec<String> = many
                .iter()
                .enumerate()
                .map(|(i, d)| match &d.until {
                    Some(until) if until == "after that" && i > 0 => {
                        // "then they hold": the name was just said.
                        let same = many[i - 1].who.ids == d.who.ids;
                        // "Then a nest box, then three rookclaws"
                        if matches!(d.deed, Deed::Build | Deed::Train) && same
                            && let Some(whom) = &d.whom
                        {
                            return format!("then {whom}");
                        }
                        let bare = Did { who: if same { Named { name: String::new(), ..d.who.clone() } } else { d.who.clone() }, ..(*d).clone() };
                        format!("then {}", plain(&bare))
                    }
                    Some(until) if waits(d) => format!("{until}, {}", plain(d)),
                    Some(_) => plain(d),
                    None if d.deed == Deed::PullBackHurt => "the hurt go home".into(),
                    None => plain(d),
                })
                .collect();
            let tail = if failed.is_none() { wit.choose(TAILS, many.len()) } else { "" };
            sentences(format!("{}. {tail}", join(&said)).trim_end())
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
        [rest @ .., last] if last.starts_with("then ") => format!("{}, {last}", rest.join(", ")),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A standing order did something by itself.
pub fn to_news(did: &Did, wit: &mut Wit) -> Answer {
    let line = wit.line_for(did);
    Answer::new(true, fill(line, did))
}

/// Everything that is not an order.
pub fn to_words(said: &Said, text: &str, field: &Field, duties: &Duties, wit: &mut Wit) -> Answer {
    match said {
        Said::Talk(talk) => {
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
                Some(word) if word == "parcel" => "No parcel lies there now. When one falls, you will hear me.".into(),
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

fn refusal(cannot: &Cannot, field: &Field, wit: &mut Wit) -> String {
    let mine: Vec<&Unit> = field.mine.iter().collect();
    let we_have = count_up(&mine);
    match cannot {
        Cannot::Nobody { asked } => {
            let line = wit.choose(
                &[
                    "No {asked} here. I checked twice. We have {have}.",
                    "I looked for {asked} and found {have}.",
                    "{asked}? Not today. There's {have}, though!",
                ],
                0,
            );
            sentences(&line.replace("{asked}", asked).replace("{have}", &we_have))
        }
        Cannot::NobodyThere => "There's nobody here to tell. Just me.".into(),
        Cannot::NoFoes => wit
            .choose(
                &[
                    "Nobody to fight. I looked under everything.",
                    "No enemies! Enjoy it. It never lasts.",
                    "No one there. I'd love to. Give it a minute.",
                ],
                0,
            )
            .into(),
        Cannot::NoSuchFoe { asked } => {
            let seen: Vec<&Unit> = field.seen_foes().collect();
            if seen.is_empty() {
                format!("I don't see any {asked}. I don't see anyone. Try \"attack\" and we'll follow the noise.")
            } else {
                format!("I don't see any {asked} over there. I see {}.", count_up(&seen))
            }
        }
        Cannot::NoSuchPlace { asked } => {
            let near = suggest::places(field);
            let line = wit.choose(
                &["There's no {asked} here. I'd have noticed. Probably.", "No {asked} on my map. I drew the map, so."],
                0,
            );
            let line = line.replace("{asked}", asked);
            match near.first() {
                Some(place) => format!("{line} There's {place}."),
                None => line,
            }
        }
        Cannot::UnseenHouse => {
            "I don't know of one over there. Somebody would have to look. Try \"scout their base\".".into()
        }
        Cannot::NoBridge => "Nothing to cross here. We could lie down and be a bridge. No?".into(),
        Cannot::NoWorkers => wit
            .choose(&["Nobody here works. They're fighters. Or cats.", "We'd need workers for that. We have attitude."], 0)
            .into(),
        Cannot::Down { who, stays: true } => format!("{who} stays. Nothing I say will change that."),
        Cannot::Down { who, .. } => format!("{who} is lying down. Somebody has to go and stand there first."),
        Cannot::NoMason => "We don't mend houses. We build new ones and don't talk about the old ones.".into(),
        Cannot::OnlyMagpies => "Only a magpie can pick that up. Everybody else just sneezes glitter.".into(),
        Cannot::NotTheirJob { who } => format!("Gathering? That's beneath {who}. Literally. It's on the ground."),
        Cannot::NothingToGather { what } => format!("I don't see {what} on this map. I'd have eaten it."),
        Cannot::Lacks { what, lack } => {
            let (bare, what) = (what, capital(what));
            match lack {
                Lack::Food { needs, have } => format!("{what} costs {needs} food. We have {have}. I can offer encouragement."),
                Lack::Gpu { needs, have } => format!("{what} costs {needs} GPU. We have {have}. I'm not giving you mine."),
                Lack::Room { supply, cap } => {
                    let map = cc_sim::ai::fsm::faction_map(field.faction);
                    format!("No room for {bare}: {supply} of {cap} beds taken. Build a {}.", building_name(map.supply))
                }
                Lack::Workers => format!("{what} needs a worker. Everyone looked at the floor."),
            }
        }
        Cannot::NobodyTrains { what, can } if can.is_empty() => {
            format!("Nowhere to train {what}. What you see is what we have: {we_have}.")
        }
        Cannot::NobodyTrains { what, can } => {
            let some: Vec<String> = can.iter().take(3).cloned().collect();
            format!("Nobody here trains {what}. I can get you {}.", join(&some))
        }
        Cannot::NotYet { what, needs } => format!("No {what} before we research {needs}. Rules. I didn't make them."),
        Cannot::NoBuilding { what } => format!("For that we need {what} first."),
        Cannot::NoRoom => "No room to build there. I measured. With a cat.".into(),
        Cannot::NoBuildingHere => "No building on this one. We travel light.".into(),
        Cannot::NoUpgrade => "There's nothing left to invent there. We peaked.".into(),
        Cannot::HaveUpgrade { what } => format!("We already have {what}. Look how good we look."),
        Cannot::NotReady { what } => format!("{} isn't ready yet. It's cooling down. Like soup.", capital(what)),
        Cannot::NobodyCan { what, takes: Some(who) } => {
            format!("{} takes {}. We have none. I checked twice.", capital(what), super::act::article(who))
        }
        Cannot::NotTheirTrick { what, whose } => {
            format!("{} is what {} does. We have one! Just not that one.", capital(what), super::act::article(whose))
        }
        Cannot::NobodyCan { what, .. } => format!("Nobody here can do {what}. I can't either. I asked myself."),
        Cannot::AlreadyThere { place } => format!("Already {}! Fastest order I ever carried out.", if place == "here" { "here".into() } else { at(place) }),
        Cannot::NothingToForget => "Nothing in the queue. My conscience is clear.".into(),
        Cannot::NoDoctor => "Everybody's fine! Write that down, it's rare.".into(),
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
                return format!("{advice}. That's the plan. It's mostly your plan.");
            }
            match (goal, idea) {
                (Some(goal), Some(idea)) => format!("The goal: {goal}. I'd start with \"{idea}\"."),
                (Some(goal), None) => format!("The goal: {goal}. I believe in us."),
                (None, Some(idea)) => format!("I'd try \"{idea}\". But I'd try anything."),
                (None, None) => "Nothing left to do! I'm as surprised as you are.".into(),
            }
        }
        Question::CanMake => format!("{} {}", can_train(field), can_build(field)),
        Question::CanBuild => can_build(field),
        Question::CanTrain => can_train(field),
        Question::CanResearch => can_research(field),
        Question::Costs(about) => costs(about, field),
        Question::HowMany(about) => how_many(about, field),
        Question::WhereIs(about) => where_is(about, field),
        Question::HowAre(about) => how_are(about, field),
        Question::WhatIs(about) => what_is(about, field, wit),
        Question::HowToBeat(about) => how_to_beat(about, field),
        Question::Stores => {
            let p = field.purse;
            format!("{} food, {} GPU, {} of {} beds taken. Rich! Relatively.", p.food, p.gpu, p.supply, p.cap)
        }
        Question::Dunno => wit
            .choose(
                &[
                    "Good question. I can tell you how many they are, what things cost and what we can build. Not that.",
                    "I don't know. I could make something up. I've been told not to.",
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
                n => format!("{} of us {} busy. The rest supervise. I'm only waiting for you.", capital(&number_word(n)), if n == 1 { "is" } else { "are" }),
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
        return "Nothing. Nobody here knows which end of a hammer is up. Train a worker first.".into();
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
        return "Nobody trains anybody here. What you see is what we have.".into();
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

fn how_many(about: &About, field: &Field) -> String {
    if about.theirs {
        let seen: Vec<&Unit> = field.seen_foes().collect();
        let fighters: Vec<UnitKind> = field.met.iter().copied().filter(|k| !k.is_worker()).collect();
        let workers = field.met.len() - fighters.len();
        let (some, more) = (!seen.is_empty(), field.met.len() > seen.len());
        let now = if some { format!("I see {} now.", count_up(&seen)) } else { "None in sight.".into() };
        if field.met.is_empty() && !some {
            return match field.foes.len() {
                0 => "Of them? None. I counted twice, it was easy.".into(),
                _ => "I haven't seen one of them yet. I hear some. Somebody could go and look.".into(),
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
        n if n == all.len() => format!("{}: {}. I counted the tails.", capital(&number_word(n)), count_up(&units)),
        _ => format!("{}. I counted the tails.", capital(&count_up(&units))),
    }
}

fn side_from_us(field: &Field, spot: cc_core::coords::GridPos) -> &'static str {
    center(field.mine.iter().map(|u| u.at)).and_then(|us| Side::of(us, spot)).map_or("right here", Side::word)
}

fn where_is(about: &About, field: &Field) -> String {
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
                return sentences(&format!("{} {are} right in front of you. Wave!", named.name));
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
        return format!("I see {}, {} of us. Don't wave.", count_up(&seen), side_from_us(field, nearest));
    }
    if let Some(at) = center(field.foes.iter().map(|u| u.at)) {
        return format!("Nobody in sight. My sensors say {}. My sensors are... enthusiastic.", side_from_us(field, at));
    }
    "Nowhere! There's nobody. I'm suspicious too.".into()
}

fn how_are(about: &About, field: &Field) -> String {
    let who = about.who.as_ref().filter(|_| !about.theirs);
    let units = who.map(|w| super::act::members(w, field)).filter(|u| !u.is_empty());
    if let Some([one]) = units.as_deref() {
        let percent = (one.health() * 100.0).round() as i32;
        let name = capital(&name_units(&[one], field).name);
        return match percent {
            95.. => format!("{name} is fine. Annoyingly fine."),
            50.. => format!("{name} is at {percent} percent and says it's nothing."),
            _ => format!("{name} is at {percent} percent. I'd pull back. I'd say it nicely."),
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
    format!("{} of us, {state}, {fight}. I'm calling it good.", capital(&number_word(all.len())))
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
fn waits(did: &Did) -> bool {
    let starts_later = did.until.as_ref().is_some_and(|u| u.starts_with("when "));
    !matches!(did.deed, Deed::PullBackHurt | Deed::KeepTraining) || did.deed == Deed::KeepTraining && starts_later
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
        return how_many(&About { theirs: true, ..About::default() }, field);
    }
    wit.choose(
        &[
            "I'd explain it, but I'd be making it up. That's more of a Gemineye thing.",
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
