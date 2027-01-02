//! The person speaks to the Claude that commands. Whatever is typed or said and
//! is no order that the game understands reaches it as `player_said`, and so does
//! every sentence that begins with its name; the line at the foot says "Claude
//! heard you" ([`cc_voice::words::world::ClaudeListens`]). What the person orders
//! with the mouse reaches it as `player_order`.

use bevy::prelude::*;
use serde_json::json;

use cc_agent::commander::events::{CommanderEvents, player_order_system};
use cc_agent::commander::session::CommanderLink;
use cc_agent::runner::ManualScriptTriggers;
use cc_agent::script_registry::ScriptRegistry;
use cc_sim::resources::SimClock;
use cc_voice::VoiceSet;
use cc_voice::events::{Heard, VoiceOutcome};
use cc_voice::status::VoiceStatus;
use cc_voice::words::world::ClaudeListens;

use crate::LOCAL_PLAYER;
use crate::ui::goals::Commanded;

pub struct SaidToClaudePlugin;

impl Plugin for SaidToClaudePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ClaudeListens>()
            .init_resource::<Commanded>()
            .init_resource::<CommanderLink>()
            .init_resource::<CommanderEvents>()
            .init_resource::<ManualScriptTriggers>()
            .add_systems(
                Update,
                (
                    (|link: Res<CommanderLink>, mut claude: ResMut<ClaudeListens>, mut commanded: ResMut<Commanded>| {
                        claude.0 = link.here;
                        commanded.set_if_neq(Commanded(link.here));
                    })
                    .before(VoiceSet::Consume),
                    words_to_claude.after(cc_voice::pipeline::record_outcomes),
                ),
            )
            // After every hand that gives orders.
            .add_systems(PostUpdate, player_order_system.run_if(|link: Res<CommanderLink>| link.here));
    }
}

/// Orders the game understood have acted, and orders it refused stay refused.
/// Words with no order in them run any lieutenant that lists a phrase in them
/// among its intents. Those words, and orders the game could not finish ("claude
/// please attack the left flank"), reach Claude.
fn words_to_claude(
    mut outcomes: MessageReader<VoiceOutcome>,
    link: Res<CommanderLink>,
    clock: Res<SimClock>,
    registry: Res<ScriptRegistry>,
    mut triggers: ResMut<ManualScriptTriggers>,
    mut events: ResMut<CommanderEvents>,
    mut status: ResMut<VoiceStatus>,
) {
    for outcome in outcomes.read() {
        let text = outcome.text.trim();
        if text.is_empty() {
            continue;
        }
        let answer = outcome.result.as_ref().ok().filter(|_| !outcome.told);
        // A refused order ("no hissers to command", "voice is off in this
        // mission") stays refused: it must not fall through to scripts.
        // Unparsed orders go only to the commander: "claude please attack
        // the left flank" must not fire a lieutenant whose intent is "attack".
        let fired = match (outcome.heard, answer) {
            (Heard::Order, Some(did)) => {
                events.push(clock.tick, "voice_order", json!({"said": text, "did": did}));
                continue;
            }
            (Heard::Order, None) => continue,
            (Heard::Talk, None) => scripts_for_speech(&registry, text),
            _ => Vec::new(),
        };
        let mut heard = Vec::new();
        if !fired.is_empty() {
            for name in &fired {
                events.push(clock.tick, "script_triggered", json!({"script": name, "said": text}));
            }
            heard.push(format!("ran {}", fired.join(", ")));
            triggers.triggered.extend(fired);
        }
        if link.here {
            let mut said = json!({"text": text});
            // Le Chat knew what to say to that.
            if let Some(answer) = answer {
                said["answered"] = json!(answer);
            }
            events.push(clock.tick, "player_said", said);
            heard.push("told your commander".to_string());
        }
        if !heard.is_empty()
            && answer.is_none()
            && let Some(last) = status.last.as_mut()
            && last.text == outcome.text
        {
            last.result = Ok(heard.join("; "));
        }
    }
}

/// The player's lieutenants with an intent phrase in `said`.
fn scripts_for_speech(registry: &ScriptRegistry, said: &str) -> Vec<String> {
    let said = format!(" {} ", said.to_lowercase().replace(|c: char| !c.is_alphanumeric(), " "));
    registry
        .scripts
        .iter()
        .filter(|s| s.player_id == LOCAL_PLAYER && s.enabled)
        .filter(|s| s.intents.iter().any(|i| said.contains(&format!(" {i} "))))
        .map(|s| s.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_runs_lieutenants_by_whole_phrase() {
        let mut registry = ScriptRegistry::default();
        let mut reg = cc_agent::events::ScriptRegistration::from_source(
            "-- Intents: fall back, rally_up\n",
            "regroup",
            LOCAL_PLAYER,
        );
        reg.name = "regroup".into();
        registry.register(reg);
        assert_eq!(scripts_for_speech(&registry, "Rally up, cats!"), vec!["regroup"]);
        assert_eq!(scripts_for_speech(&registry, "everyone FALL BACK"), vec!["regroup"]);
        assert!(scripts_for_speech(&registry, "fallback").is_empty(), "whole words only");
        assert!(scripts_for_speech(&registry, "rally").is_empty());
    }

    /// Found by the commander verifier: "selected attack" with nothing
    /// selected was refused by the grammar, fell through as free speech, and
    /// the starter basic_attack (intent "attack") sent the whole army.
    /// Found by the second verifier: an order the grammar could not finish
    /// ("claude please attack the left flank") never reached the commander.
    #[test]
    fn refused_voice_orders_run_no_scripts() {
        use cc_voice::events::{Heard, VoiceOutcome};
        let mut world = World::new();
        let mut registry = ScriptRegistry::default();
        registry.register(cc_agent::events::library_registration(
            include_str!("../../../assets/scripts/basic_attack.lua"),
            "basic_attack",
            LOCAL_PLAYER,
        ));
        world.insert_resource(registry);
        world.insert_resource(CommanderLink { serving: true, here: true });
        world.insert_resource(SimClock::default());
        world.init_resource::<ManualScriptTriggers>();
        world.init_resource::<CommanderEvents>();
        world.init_resource::<cc_voice::status::VoiceStatus>();
        world.init_resource::<Messages<VoiceOutcome>>();
        let mut schedule = Schedule::default();
        schedule.add_systems(words_to_claude);

        let mut say = |world: &mut World, outcome: VoiceOutcome| {
            world.resource_mut::<Messages<VoiceOutcome>>().write(outcome);
            schedule.run(world);
            let fired = std::mem::take(&mut world.resource_mut::<ManualScriptTriggers>().triggered);
            let (events, _) = world.resource::<CommanderEvents>().since(0, 100);
            let kinds: Vec<String> = events.iter().map(|e| e.kind.clone()).collect();
            *world.resource_mut::<CommanderEvents>() = CommanderEvents::default();
            (fired, kinds)
        };

        let refused = VoiceOutcome::refused("selected attack", "no selected to command");
        assert_eq!(say(&mut world, refused), (vec![], vec![]));
        let voice_off = VoiceOutcome::refused("attack", "voice is off in this mission");
        assert_eq!(say(&mut world, voice_off), (vec![], vec![]));
        let talk = VoiceOutcome::not_caught("we attack at dawn");
        assert_eq!(
            say(&mut world, talk),
            (
                vec!["basic_attack".to_string()],
                vec!["script_triggered".to_string(), "player_said".to_string()]
            )
        );
        let unparsed = VoiceOutcome::heard(
            "claude please attack the left flank",
            "didn't catch \"claude\"",
            Heard::Unparsed,
        );
        assert_eq!(say(&mut world, unparsed), (vec![], vec!["player_said".to_string()]));
    }
}
