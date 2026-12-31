//! The live game as a commander host: `--mcp [--mcp-port N] [--mcp-profile
//! frontier|local]` serves the tool core over Streamable HTTP on 127.0.0.1.
//! How to connect: docs/PLAY_WITH_CLAUDE.md.
//!
//! Tool calls arrive on server threads and reach the ECS world as jobs over
//! a channel ([`cc_agent::commander::host::run_host_jobs`]); the frame never
//! waits for a model. This module also keeps the commander's view of what
//! the screen shows (scene, dialogue, choices, the explore scene), carries
//! out its story and explore requests, takes screenshots, runs time, and
//! hands free speech to the commander.

use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

use cc_agent::commander::assistant::{AssistantLink, ClaudeAssistant};
use cc_agent::commander::events::{CommanderEvents, reset_watch};
use cc_agent::commander::host::{ChannelHost, ScreenshotRequests, run_host_jobs};
use cc_agent::commander::mcp;
use cc_agent::commander::session::{
    ChoiceView, CommanderInbox, CommanderSession, CommanderView, DialogueView, ExploreAction,
    ExploreThing, ExploreView, StoryAction, TimeMode,
};
use cc_agent::commander::{Commander, Profile};
use cc_agent::runner::{ManualScriptTriggers, ScriptRegistry};
use cc_core::components::Position;
use cc_core::coords::GridPos;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{MapResource, SimClock};
use serde_json::json;

use crate::LOCAL_PLAYER;
use crate::explore::{ExploreNpc, ExploreState};
use crate::mission_loader::{MissionEntry, MissionRequest, MissionSource, PendingMissionRequest};
use crate::ui::dialogue::DialogueState;

/// `--mcp` and its options.
#[derive(Debug, Clone, PartialEq)]
pub struct McpArgs {
    pub port: u16,
    pub profile: Profile,
}

/// Parse `--mcp [--mcp-port N] [--mcp-profile frontier|local]`.
pub fn parse_mcp_args(args: &[String]) -> Result<Option<McpArgs>, String> {
    if !args.iter().any(|a| a == "--mcp") {
        return Ok(None);
    }
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .map(|i| args.get(i + 1).cloned().ok_or(format!("{flag} needs a value")))
            .transpose()
    };
    let port = match value("--mcp-port")? {
        Some(p) => p.parse().map_err(|_| format!("--mcp-port {p}: not a port"))?,
        None => 0,
    };
    let profile = match value("--mcp-profile")? {
        Some(p) => p.parse()?,
        None => Profile::Frontier,
    };
    Ok(Some(McpArgs { port, profile }))
}

/// The game's own handle to its tool core (for the in-game assistant).
#[derive(Resource, Clone)]
pub struct CommanderHost(pub Arc<ChannelHost>);

/// Set while an MCP server is up: free speech goes to the commander.
#[derive(Resource, Default)]
pub struct CommanderLink {
    pub serving: bool,
}

/// An interact the commander asked for, being walked to.
#[derive(Resource, Default)]
struct PendingInteract {
    id: Option<String>,
    started: f32,
    /// For an NPC: the tile the hero is walking toward it at, and its reach.
    /// A walking NPC is followed until the hero is in reach.
    npc: Option<(GridPos, i32)>,
}

pub struct CommanderPlugin {
    pub mcp: Option<McpArgs>,
}

impl Plugin for CommanderPlugin {
    fn build(&self, app: &mut App) {
        let (host, jobs) = ChannelHost::new();
        let host = Arc::new(host);
        app.insert_resource(jobs)
            .insert_resource(CommanderHost(host.clone()))
            .insert_resource(CommanderSession {
                player_id: LOCAL_PLAYER,
                ..default()
            })
            .init_resource::<CommanderView>()
            .init_resource::<CommanderInbox>()
            .init_resource::<CommanderEvents>()
            .init_resource::<ScreenshotRequests>()
            .init_resource::<CommanderLink>()
            .init_resource::<PendingInteract>()
            .add_systems(First, run_host_jobs)
            .add_systems(
                Update,
                (
                    apply_time_control,
                    mirror_view,
                    apply_story_requests,
                    apply_explore_requests,
                    take_screenshots,
                    cc_agent::commander::events::commander_watch_system,
                )
                    .chain(),
            );
        #[cfg(feature = "native")]
        app.add_systems(
            Update,
            voice_to_commander.after(cc_voice::pipeline::record_outcomes),
        );

        if let Some(assistant) = claude_assistant(&host) {
            app.insert_resource(assistant);
        }

        if let Some(args) = &self.mcp {
            // A small local model takes seconds per call and has no time
            // tool: the game waits for it, moving only on `wait`.
            if args.profile == Profile::Local {
                app.insert_resource(CommanderSession {
                    player_id: LOCAL_PLAYER,
                    mode: TimeMode::Paused,
                    ..default()
                });
            }
            let commander = Commander::new(host, args.profile);
            // CC_MCP_TOKEN keeps one token across launches, so a client
            // configured once (`claude mcp add ...`) keeps working.
            let token = std::env::var("CC_MCP_TOKEN")
                .ok()
                .filter(|t| t.len() >= 16)
                .unwrap_or_else(mcp::new_token);
            match mcp::serve_http(commander, args.port, token) {
                Ok(ep) => {
                    app.insert_resource(CommanderLink { serving: true });
                    let file = mcp::write_endpoint_file(&ep, args.profile.as_str());
                    println!(
                        "MCP ({} profile): {}  token {}",
                        args.profile.as_str(),
                        ep.url,
                        ep.token
                    );
                    match file {
                        Ok(path) => println!(
                            "MCP config written to {} (claude --mcp-config {0})",
                            path.display()
                        ),
                        Err(e) => eprintln!("MCP config file not written: {e}"),
                    }
                    println!(
                        "Connect: claude mcp add --transport http clawed-command {} --header \"Authorization: Bearer {}\"",
                        ep.url, ep.token
                    );
                }
                Err(e) => eprintln!("MCP server did not start: {e}"),
            }
        }
    }
}

/// `CLAWED_LLM_BACKEND=claude`: the in-game AI agent runs on Claude through
/// this tool core, by API key (`CLAWED_API_KEY` or `ANTHROPIC_API_KEY`) or,
/// with no key, by `claude -p` against a private MCP endpoint of the game.
fn claude_assistant(host: &Arc<ChannelHost>) -> Option<ClaudeAssistant> {
    let backend = std::env::var("CLAWED_LLM_BACKEND").ok()?;
    if !backend.eq_ignore_ascii_case("claude") {
        return None;
    }
    let commander = Commander::new(host.clone(), Profile::Frontier).with_campaign_tiers();
    let key = ["CLAWED_API_KEY", "ANTHROPIC_API_KEY"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
    let link = match key {
        Some(api_key) => AssistantLink::Api {
            api_key,
            model: std::env::var("CLAWED_LLM_MODEL")
                .unwrap_or_else(|_| cc_agent::commander::assistant::DEFAULT_MODEL.into()),
        },
        None => match mcp::serve_http(commander.clone(), 0, mcp::new_token()) {
            Ok(ep) => AssistantLink::Cli {
                mcp_config: json!({"mcpServers": {"clawed-command": {
                    "type": "http",
                    "url": ep.url,
                    "headers": {"Authorization": format!("Bearer {}", ep.token)},
                }}})
                .to_string(),
            },
            Err(e) => {
                eprintln!("AI agent on Claude: no MCP endpoint ({e})");
                return None;
            }
        },
    };
    Some(ClaudeAssistant { commander, link })
}

/// Run or hold the sim as the session asks: real time at a speed, or the
/// commander's pause that runs only up to `run_until`.
fn apply_time_control(
    mut session: ResMut<CommanderSession>,
    clock: Res<SimClock>,
    mut time: ResMut<Time<Virtual>>,
    mut applied: Local<Option<(bool, f32)>>,
) {
    if session.mode == TimeMode::Paused
        && session.run_until.is_some_and(|t| clock.tick >= t)
    {
        session.run_until = None;
    }
    let run = session.sim_should_run(clock.tick);
    let speed = session.sim_speed();
    if *applied == Some((run, speed)) {
        return;
    }
    if run {
        time.unpause();
    } else {
        time.pause();
    }
    time.set_relative_speed(speed);
    *applied = Some((run, speed));
}

fn scene_name(campaign: &CampaignState, explore: &ExploreState, strait: bool) -> &'static str {
    match campaign.phase {
        CampaignPhase::MainMenu => "title",
        CampaignPhase::WorldMap => "world_map",
        CampaignPhase::ActTitleCard => "title_card",
        CampaignPhase::Briefing => "briefing",
        CampaignPhase::Debriefing => "debrief",
        CampaignPhase::InMission | CampaignPhase::Inactive => {
            if explore.is_scene {
                "explore"
            } else if strait {
                "strait"
            } else {
                "rts"
            }
        }
    }
}

/// Refresh the commander's view of the screen, and log what changed.
fn mirror_view(
    campaign: Res<CampaignState>,
    explore: Res<ExploreState>,
    dialogue: Res<DialogueState>,
    strait: Option<Res<cc_sim::strait_sim::StraitState>>,
    heroes: Query<&Position>,
    npcs: Query<&ExploreNpc>,
    clock: Res<SimClock>,
    mut view: ResMut<CommanderView>,
    mut events: ResMut<CommanderEvents>,
    mut commands: Commands,
) {
    let tick = clock.tick;
    let scene = scene_name(&campaign, &explore, strait.is_some()).to_string();
    let mission = campaign.current_mission.as_ref().map(|m| m.id.clone());
    if view.scene != scene || view.mission != mission {
        events.push(tick, "scene", json!({"scene": scene, "mission": mission}));
        if view.mission != mission {
            commands.queue(|w: &mut World| reset_watch(w));
        }
    }

    let line = (dialogue.active)
        .then(|| dialogue.queue.get(dialogue.current_index))
        .flatten()
        .map(|l| DialogueView {
            speaker: l.speaker.clone(),
            text: l.text.clone(),
            lines_left: dialogue.queue.len().saturating_sub(dialogue.current_index + 1),
            upcoming: dialogue
                .queue
                .iter()
                .skip(dialogue.current_index + 1)
                .map(|l| format!("{}: {}", l.speaker, l.text))
                .collect(),
        });
    if let Some(l) = line.as_ref().filter(|_| line != view.dialogue) {
        events.push(tick, "dialogue", json!({"speaker": l.speaker, "text": l.text, "lines_left": l.lines_left}));
    }

    let choice = explore.choice.as_ref().map(|c| ChoiceView {
        prompt: c.prompt.clone(),
        options: c.options.clone(),
    });
    if let Some(c) = choice.as_ref().filter(|_| choice != view.choice) {
        events.push(tick, "choice", json!({"prompt": c.prompt, "options": c.options}));
    }

    let explore_view = (explore.is_scene).then(|| {
        let runtime = explore.runtime.as_ref();
        let hero = explore
            .hero
            .and_then(|h| heroes.get(h).ok())
            .map(|p| p.world.to_grid());
        let mut things = Vec::new();
        if let Some(rt) = runtime {
            let scene = rt.scene();
            for it in &scene.interactables {
                if rt.is_visible(&it.id, &*campaign, hero) {
                    things.push(ExploreThing {
                        id: it.id.clone(),
                        kind: "thing",
                        label: it.prompt.clone(),
                        x: it.pos.x,
                        y: it.pos.y,
                    });
                }
            }
            for n in npcs.iter().filter(|n| rt.is_visible(&n.id, &*campaign, hero)) {
                let name = scene
                    .npcs
                    .iter()
                    .find(|d| d.id == n.id)
                    .map(|d| d.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| n.id.clone());
                let t = n.tile();
                things.push(ExploreThing {
                    id: n.id.clone(),
                    kind: "npc",
                    label: name,
                    x: t.x,
                    y: t.y,
                });
            }
        }
        ExploreView {
            hero: hero.map(|h| [h.x, h.y]),
            focus: explore.focus.as_ref().map(|f| format!("{} ({})", f.prompt, f.id)),
            things,
            says: explore
                .says
                .iter()
                .filter(|b| b.shown())
                .map(|b| format!("{}: {}", b.speaker, b.text))
                .collect(),
            hud: runtime.and_then(|r| r.hud_text(&*campaign)),
            busy: runtime.is_some_and(|r| r.is_busy()),
        }
    });
    if let (Some(new), Some(old)) = (&explore_view, &view.explore) {
        for said in new.says.iter().filter(|s| !old.says.contains(s)) {
            events.push(tick, "said", json!({"line": said}));
        }
    }

    view.scene = scene;
    view.mission = mission;
    view.briefing = campaign
        .current_mission
        .as_ref()
        .filter(|_| campaign.phase == CampaignPhase::Briefing)
        .map(|m| m.briefing_text.clone());
    view.dialogue = line;
    view.choice = choice;
    view.explore = explore_view;
}

/// Carry out queued story requests the way the player's keys would.
fn apply_story_requests(
    mut inbox: ResMut<CommanderInbox>,
    mut dialogue: ResMut<DialogueState>,
    mut campaign: ResMut<CampaignState>,
    mut explore: ResMut<ExploreState>,
    mut requests: ResMut<PendingMissionRequest>,
) {
    for action in std::mem::take(&mut inbox.story) {
        match action {
            StoryAction::Advance => {
                if dialogue.active {
                    let next = dialogue.current_index + 1;
                    if next >= dialogue.queue.len() {
                        dialogue.active = false;
                    } else {
                        dialogue.current_index = next;
                        dialogue.chars_revealed = 0;
                        dialogue.char_timer = 0.0;
                        dialogue.seat_current_speaker();
                    }
                } else if campaign.phase == CampaignPhase::Briefing {
                    campaign.phase = CampaignPhase::InMission;
                } else if campaign.phase == CampaignPhase::Debriefing {
                    requests.set(crate::ui::debrief::auto_advance_request(&campaign));
                }
            }
            StoryAction::Skip => dialogue.active = false,
            StoryAction::Choose(n) => {
                if explore.choice.as_ref().is_some_and(|c| n < c.options.len()) {
                    explore.choice_pick = Some(n);
                }
            }
            StoryAction::Start(id) => requests.set(MissionRequest::Start {
                source: MissionSource::Id(id),
                entry: MissionEntry::Briefing,
            }),
            StoryAction::Retry => requests.set(MissionRequest::Restart),
        }
    }
}

/// The nearest walkable tile within `radius` of `target`, from where the hero is.
fn stand_tile(map: &cc_core::map::GameMap, hero: GridPos, target: GridPos, radius: i32) -> GridPos {
    let mut best: Option<(i32, GridPos)> = None;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let p = GridPos::new(target.x + dx, target.y + dy);
            if !map.is_passable(p) {
                continue;
            }
            let d = (p.x - hero.x).abs() + (p.y - hero.y).abs();
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, p));
            }
        }
    }
    best.map_or(target, |(_, p)| p)
}

/// Walk the hero, or walk up to something and press F.
fn apply_explore_requests(
    time: Res<Time<Real>>,
    clock: Res<SimClock>,
    mut inbox: ResMut<CommanderInbox>,
    mut explore: ResMut<ExploreState>,
    mut pending: ResMut<PendingInteract>,
    mut events: ResMut<CommanderEvents>,
    campaign: Res<CampaignState>,
    heroes: Query<&Position>,
    npcs: Query<&ExploreNpc>,
    map: Res<MapResource>,
) {
    let now = time.elapsed_secs();
    let hero = explore
        .hero
        .and_then(|h| heroes.get(h).ok())
        .map(|p| p.world.to_grid());
    for action in std::mem::take(&mut inbox.explore) {
        match action {
            ExploreAction::Walk(to) => explore.walk_to = Some(to),
            ExploreAction::Interact(id) => {
                let target = explore.runtime.as_ref().and_then(|rt| {
                    let scene = rt.scene();
                    scene
                        .interactables
                        .iter()
                        .find(|i| i.id == id && rt.is_visible(&i.id, &*campaign, hero))
                        .map(|i| (i.pos, i.radius(scene), false))
                        .or_else(|| {
                            let npc = npcs.iter().find(|n| n.id == id)?;
                            let r = scene.npcs.iter().find(|n| n.id == id).map_or(1, |n| n.radius(scene));
                            Some((npc.tile(), r, true))
                        })
                });
                match (target, hero) {
                    (Some((pos, radius, is_npc)), Some(h)) => {
                        let radius = radius.max(1);
                        explore.walk_to = Some(stand_tile(&map.map, h, pos, radius));
                        explore.interact_request = Some(id.clone());
                        pending.id = Some(id);
                        pending.started = now;
                        pending.npc = is_npc.then_some((pos, radius));
                    }
                    _ => events.push(
                        clock.tick,
                        "interact_failed",
                        json!({"id": id, "reason": format!("nothing called '{id}' is here now (see explore look)")}),
                    ),
                }
            }
        }
    }
    // Follow a walking NPC: aim again whenever it has moved on.
    if let (Some(id), Some((aimed, radius)), Some(h)) = (&pending.id, pending.npc, hero)
        && let Some(now_at) = npcs.iter().find(|n| &n.id == id).map(ExploreNpc::tile)
        && now_at != aimed
    {
        explore.walk_to = Some(stand_tile(&map.map, h, now_at, radius));
        pending.npc = Some((now_at, radius));
    }
    // The explore tick clears the request when it presses F.
    if let Some(id) = pending.id.clone() {
        if explore.interact_request.is_none() {
            events.push(clock.tick, "interacted", json!({"id": id}));
            pending.id = None;
        } else if now - pending.started > 15.0 {
            explore.interact_request = None;
            events.push(
                clock.tick,
                "interact_failed",
                json!({"id": id, "reason": "the hero could not reach it, or it does not respond now"}),
            );
            pending.id = None;
        }
    }
}

/// Capture the window for every pending `screenshot` call.
fn take_screenshots(mut commands: Commands, mut requests: ResMut<ScreenshotRequests>) {
    if requests.0.is_empty() {
        return;
    }
    let waiting = std::mem::take(&mut requests.0);
    commands
        .spawn(Screenshot::primary_window())
        .observe(move |captured: On<ScreenshotCaptured>| {
            let png = encode_png(&captured.image);
            for tx in &waiting {
                let _ = tx.send(png.clone());
            }
        });
}

/// A captured frame as PNG, at most 1024 pixels wide.
fn encode_png(image: &Image) -> Result<Vec<u8>, String> {
    let rgb = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| format!("frame not readable: {e:?}"))?
        .to_rgb8();
    let rgb = if rgb.width() > 1024 {
        let h = rgb.height() * 1024 / rgb.width();
        image::imageops::resize(&rgb, 1024, h, image::imageops::FilterType::Triangle)
    } else {
        rgb
    };
    let mut out = std::io::Cursor::new(Vec::new());
    rgb.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encode: {e}"))?;
    Ok(out.into_inner())
}

/// Voice: unit orders the grammar understood already acted, and orders it
/// refused stay refused. Words with no order in them run any lieutenant that
/// lists a phrase in them among its intents. Those words, and orders the
/// grammar could not finish ("claude please attack the left flank"), reach a
/// connected outside commander as "player said".
#[cfg(feature = "native")]
fn voice_to_commander(
    mut outcomes: MessageReader<cc_voice::events::VoiceOutcome>,
    link: Res<CommanderLink>,
    clock: Res<SimClock>,
    registry: Res<ScriptRegistry>,
    mut triggers: ResMut<ManualScriptTriggers>,
    mut events: ResMut<CommanderEvents>,
    mut status: ResMut<cc_voice::status::VoiceStatus>,
) {
    use cc_voice::events::Heard;
    for outcome in outcomes.read() {
        let text = outcome.text.trim();
        if text.is_empty() {
            continue;
        }
        if let Ok(did) = &outcome.result {
            events.push(clock.tick, "voice_order", json!({"said": text, "did": did}));
            continue;
        }
        // A refused order ("no hissers to command", "voice is off in this
        // mission") stays refused: it must not fall through to scripts.
        // Unparsed orders go only to the commander: "claude please attack
        // the left flank" must not fire a lieutenant whose intent is "attack".
        let fired = match outcome.heard {
            Heard::Order => continue,
            Heard::Talk => scripts_for_speech(&registry, text),
            Heard::Unparsed => Vec::new(),
        };
        let mut heard = Vec::new();
        if !fired.is_empty() {
            for name in &fired {
                events.push(clock.tick, "script_triggered", json!({"script": name, "said": text}));
            }
            heard.push(format!("ran {}", fired.join(", ")));
            triggers.triggered.extend(fired);
        }
        if link.serving {
            events.push(clock.tick, "player_said", json!({"text": text}));
            heard.push("told your commander".to_string());
        }
        if !heard.is_empty()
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

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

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
    #[cfg(feature = "native")]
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
        world.insert_resource(CommanderLink { serving: true });
        world.insert_resource(SimClock::default());
        world.init_resource::<ManualScriptTriggers>();
        world.init_resource::<CommanderEvents>();
        world.init_resource::<cc_voice::status::VoiceStatus>();
        world.init_resource::<Messages<VoiceOutcome>>();
        let mut schedule = Schedule::default();
        schedule.add_systems(voice_to_commander);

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

    #[test]
    fn mcp_flags_parse() {
        assert_eq!(parse_mcp_args(&args("--demo canyon")), Ok(None));
        assert_eq!(
            parse_mcp_args(&args("--mcp")),
            Ok(Some(McpArgs { port: 0, profile: Profile::Frontier }))
        );
        assert_eq!(
            parse_mcp_args(&args("--mcp --mcp-port 7777 --mcp-profile local")),
            Ok(Some(McpArgs { port: 7777, profile: Profile::Local }))
        );
        assert!(parse_mcp_args(&args("--mcp --mcp-profile giant")).is_err());
        assert!(parse_mcp_args(&args("--mcp --mcp-port")).is_err());
    }

    #[test]
    fn paused_session_holds_virtual_time_until_asked() {
        let mut world = World::new();
        world.insert_resource(CommanderSession {
            mode: TimeMode::Paused,
            ..default()
        });
        world.insert_resource(SimClock::default());
        world.insert_resource(Time::<Virtual>::default());
        let mut schedule = Schedule::default();
        schedule.add_systems(apply_time_control);
        schedule.run(&mut world);
        assert!(world.resource::<Time<Virtual>>().is_paused());

        world.resource_mut::<CommanderSession>().run_until = Some(5);
        schedule.run(&mut world);
        assert!(!world.resource::<Time<Virtual>>().is_paused(), "runs to tick 5");

        world.resource_mut::<SimClock>().tick = 5;
        schedule.run(&mut world);
        assert!(world.resource::<Time<Virtual>>().is_paused(), "holds again at 5");
        assert_eq!(world.resource::<CommanderSession>().run_until, None);

        let mut s = world.resource_mut::<CommanderSession>();
        s.mode = TimeMode::Realtime;
        s.speed = 2.0;
        schedule.run(&mut world);
        let t = world.resource::<Time<Virtual>>();
        assert!(!t.is_paused());
        assert_eq!(t.relative_speed(), 2.0);
    }
}
