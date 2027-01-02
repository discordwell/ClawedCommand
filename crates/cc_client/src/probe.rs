//! The game's state as text: what is on the screen, and where to click for it.
//!
//! The scenario runner reads the visible texts natively. In a browser a page
//! script asks with `cc_state()` and gets JSON, so a tool can play the real
//! page: every text and button with its place, every unit with its place on
//! the screen, the mission, its goals and how it ended.

use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiScale};
use cc_core::components::{
    AttackMoveTarget, AttackTarget, Building, Dead, Downed, Health, HeroIdentity, HoldPosition,
    MoveTarget, Owner, Position, ResourceDeposit, Selected, UnitType,
};
use cc_core::coords::WorldPos;
use cc_sim::campaign::contacts::{Proven, Unproven};
use cc_sim::campaign::front::Marches;
use cc_sim::campaign::air::Air;
use cc_sim::campaign::state::{CampaignState, Talk};
use cc_sim::resources::{GameState, MapResource, PlayerResources, SimClock};
use serde_json::{Value, json};

use crate::LOCAL_PLAYER;
use crate::moments::album::Eye;
use crate::renderer::figures::Figure;
use crate::renderer::ground::relief::on_ground;
use crate::ui::dialogue::DialogueState;
use crate::ui::goals::GoalLine;

/// A text entity a player could read right now, with its full string (spans included).
pub struct VisibleText {
    pub entity: Entity,
    pub text: String,
}

/// Every UI and world text a player could see: visible, laid out with a non-zero size (UI), and
/// not faded out.
pub fn visible_text_nodes(world: &mut World) -> Vec<VisibleText> {
    let mut found: Vec<(Entity, String)> = Vec::new();
    let mut ui = world.query::<(
        Entity,
        &Text,
        &InheritedVisibility,
        Option<&ComputedNode>,
        Option<&TextColor>,
    )>();
    for (e, text, vis, node, color) in ui.iter(world) {
        let sized = node.is_none_or(|n| n.size().x > 0.0 && n.size().y > 0.0);
        if vis.get() && sized && opaque(color) {
            found.push((e, text.0.clone()));
        }
    }
    let mut world_text =
        world.query::<(Entity, &Text2d, &InheritedVisibility, Option<&TextColor>)>();
    for (e, text, vis, color) in world_text.iter(world) {
        if vis.get() && opaque(color) {
            found.push((e, text.0.clone()));
        }
    }
    found
        .into_iter()
        .map(|(entity, mut text)| {
            if let Some(children) = world.get::<Children>(entity) {
                for child in children.iter() {
                    if let Some(span) = world.get::<TextSpan>(child) {
                        text.push_str(&span.0);
                    }
                }
            }
            VisibleText { entity, text }
        })
        .filter(|t| !t.text.trim().is_empty())
        .collect()
}

fn opaque(color: Option<&TextColor>) -> bool {
    color.is_none_or(|c| c.0.alpha() > 0.05)
}


/// Projects a map position through the game camera, as the mouse code does in
/// reverse.
pub fn world_to_viewport(world: &mut World, at: WorldPos) -> Result<Vec2, String> {
    let place = on_ground(&world.resource::<MapResource>().map, at).extend(0.0);
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), (With<Camera2d>, Without<Eye>)>();
    let (camera, transform) = cameras
        .single(world)
        .map_err(|e| format!("no single game camera: {e}"))?;
    camera
        .world_to_viewport(transform, place)
        .map_err(|e| format!("cannot project onto the screen: {e:?}"))
}

/// Where the figure of a unit is drawn right now, in viewport pixels; between
/// two steps of the simulation that is on the way to its place.
fn drawn(world: &mut World, unit: Entity) -> Option<[f32; 2]> {
    let at = world.get::<Transform>(unit)?.translation;
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), (With<Camera2d>, Without<Eye>)>();
    let (camera, transform) = cameras.single(world).ok()?;
    let p = camera.world_to_viewport(transform, at).ok()?;
    Some([p.x, p.y])
}

/// The nearest ancestor (or the node itself) that takes clicks.
pub fn clickable_ancestor(world: &World, entity: Entity) -> Option<Entity> {
    let mut cur = Some(entity);
    while let Some(node) = cur {
        if world.get::<Interaction>(node).is_some() {
            return Some(node);
        }
        cur = world.get::<ChildOf>(node).map(|c| c.parent());
    }
    None
}

/// Center of a laid-out UI node in logical pixels of the window.
pub fn node_center(world: &World, node: Entity) -> Option<Vec2> {
    let transform = world.get::<UiGlobalTransform>(node)?;
    let computed = world.get::<ComputedNode>(node)?;
    // Screens are drawn larger or smaller than the window's own measure.
    let scale = world.get_resource::<UiScale>().map_or(1.0, |s| s.0);
    Some(transform.translation * computed.inverse_scale_factor() * scale)
}

/// Its size in the same measure.
pub fn node_size(world: &World, node: Entity) -> Option<Vec2> {
    let computed = world.get::<ComputedNode>(node)?;
    let scale = world.get_resource::<UiScale>().map_or(1.0, |s| s.0);
    Some(computed.size() * computed.inverse_scale_factor() * scale)
}

/// The boxes that cover the map: left, top, width and height of each.
fn panels(world: &mut World) -> Vec<Value> {
    let mut boxes =
        world.query::<(Entity, &InheritedVisibility, Option<&BackgroundColor>, Has<ImageNode>, Has<Node>)>();
    let covering: Vec<Entity> = boxes
        .iter(world)
        .filter(|(_, seen, back, image, node)| {
            seen.get() && *node && (*image || back.is_some_and(|b| b.0.alpha() > 0.1))
        })
        .map(|(entity, ..)| entity)
        .collect();
    covering
        .into_iter()
        .filter_map(|node| {
            let (at, size) = (node_center(world, node)?, node_size(world, node)?);
            let corner = at - size / 2.0;
            (size.min_element() > 0.0)
                .then(|| json!([corner.x.round(), corner.y.round(), size.x.round(), size.y.round()]))
        })
        .collect()
}

/// Everything a tool needs to play the game, as JSON.
pub fn snapshot(world: &mut World) -> Value {
    let panels = panels(world);
    let texts: Vec<Value> = visible_text_nodes(world)
        .into_iter()
        .filter_map(|t| {
            let button = clickable_ancestor(world, t.entity);
            let shown = button.unwrap_or(t.entity);
            let (at, size) = (node_center(world, shown)?, node_size(world, shown)?);
            Some(json!({
                "text": t.text, "x": at.x.round(), "y": at.y.round(), "button": button.is_some(),
                "w": size.x.round(), "h": size.y.round(),
            }))
        })
        .collect();

    let mut unit_q = world.query_filtered::<(
        Entity,
        &Position,
        &Owner,
        &UnitType,
        &Health,
        Option<&HeroIdentity>,
        Has<Selected>,
        (Has<AttackTarget>, Has<AttackMoveTarget>, Has<MoveTarget>, Has<HoldPosition>),
        (Has<Unproven>, Has<Proven>, Has<Downed>),
    ), (Without<Dead>, Without<cc_core::components::Backdrop>)>();
    let found: Vec<_> = unit_q
        .iter(world)
        .map(|(e, pos, owner, kind, hp, hero, selected, order, (unproven, proven, down))| {
            let order = match order {
                _ if down => "down",
                (true, ..) => "attack",
                (_, true, ..) => "attack-move",
                (_, _, true, _) => "move",
                (.., true) => "hold",
                _ => "idle",
            };
            let kind = hero.map_or(format!("{:?}", kind.kind), |h| format!("{:?}", h.hero_id));
            // The sign over a contact, as the map shows it.
            let sign = if unproven { Some("?") } else { proven.then_some("!") };
            (e, pos.world, owner.player_id, kind, *hp, selected, order, sign)
        })
        .collect();
    let units: Vec<Value> = found
        .into_iter()
        .map(|(e, pos, player, kind, hp, selected, order, sign)| {
            let (sx, sy) = screen(world, pos);
            let over = world.get::<Figure>(e).map_or(&[][..], |f| &f.signs.over);
            let over: Vec<String> = over.iter().map(|(sign, _)| format!("{sign:?}")).collect();
            json!({
                "id": e.to_bits().to_string(), "kind": kind, "player": player,
                "x": pos.x.to_num::<f32>(), "y": pos.y.to_num::<f32>(), "sx": sx, "sy": sy,
                "drawn": drawn(world, e),
                "hp": hp.current.to_num::<f32>().round(), "max": hp.max.to_num::<f32>().round(),
                "selected": selected, "order": order, "sign": sign, "over": over,
            })
        })
        .collect();

    let mut building_q =
        world.query_filtered::<(&Position, &Owner, &Building, Has<Selected>), Without<Dead>>();
    let found: Vec<_> = building_q
        .iter(world)
        .map(|(p, o, b, s)| (p.world, o.player_id, format!("{:?}", b.kind), s))
        .collect();
    let buildings: Vec<Value> = found
        .into_iter()
        .map(|(pos, player, kind, selected)| {
            let (sx, sy) = screen(world, pos);
            json!({
                "kind": kind, "player": player, "x": pos.x.to_num::<f32>(),
                "y": pos.y.to_num::<f32>(), "sx": sx, "sy": sy, "selected": selected,
            })
        })
        .collect();

    let mut deposit_q = world.query_filtered::<&Position, With<ResourceDeposit>>();
    let found: Vec<_> = deposit_q.iter(world).map(|p| p.world).collect();
    let deposits: Vec<Value> = found
        .into_iter()
        .map(|pos| {
            let (sx, sy) = screen(world, pos);
            json!({"x": pos.x.to_num::<f32>(), "y": pos.y.to_num::<f32>(), "sx": sx, "sy": sy})
        })
        .collect();

    let campaign = world.resource::<CampaignState>();
    let goals = campaign.current_mission.iter().flat_map(|m| &m.objectives);
    let objectives: Vec<Value> = goals
        .map(|goal| {
            let done = campaign.objective_status.iter().any(|o| o.id == goal.id && o.completed);
            json!({"id": goal.id, "text": goal.description, "primary": goal.primary, "done": done})
        })
        .collect();
    let resources = world.get_resource::<PlayerResources>().and_then(|r| {
        let mine = r.players.get(LOCAL_PLAYER as usize)?;
        Some(json!({
            "food": mine.food, "gpu": mine.gpu_cores, "supply": mine.supply, "cap": mine.supply_cap,
        }))
    });
    let box_line = world.get_resource::<DialogueState>().filter(|d| d.active).and_then(|d| {
        let line = d.queue.get(d.current_index)?;
        Some(json!({
            "speaker": line.speaker, "text": line.text, "where": "box",
            "left": d.queue.len() - d.current_index - 1,
        }))
    });
    let air = world.get_resource::<Air>();
    let on_air = air.and_then(|a| a.line()).map(|line| {
        json!({"speaker": line.speaker, "text": line.text, "where": "bar", "left": 0})
    });
    let dialogue = box_line.or(on_air);
    let holds = world.get_resource::<Talk>().is_some_and(|t| t.holds);
    let fighting = air.is_some_and(|a| a.fighting());
    let goal = world.get_resource::<GoalLine>().filter(|g| !g.text().is_empty()).map(|g| {
        json!({
            "text": g.text(), "hint": g.hint(),
            "x": g.tip.map(|t| t.x.round()), "y": g.tip.map(|t| t.y.round()),
        })
    });
    let gathering = world.get_resource::<Marches>().and_then(|m| m.gathering(LOCAL_PLAYER).next());
    let choice = world
        .get_resource::<crate::explore::ExploreState>()
        .and_then(|e| e.choice.as_ref())
        .map(|c| json!({"prompt": c.prompt, "options": c.options}));
    let questions: Vec<Value> = campaign
        .questions
        .iter()
        .map(|q| json!({"prompt": q.prompt, "options": q.options.iter().map(|o| &o.label).collect::<Vec<_>>()}))
        .collect();
    json!({
        "goal": goal,
        "choice": choice,
        "questions": questions,
        "holds": holds,
        "fighting": fighting,
        "gathering": gathering.map(|army| json!({"there": army.there, "of": army.of})),
        "phase": format!("{:?}", campaign.phase),
        "mission": campaign.current_mission.as_ref().map(|m| m.id.clone()),
        "result": campaign.last_mission_result.as_ref().map(|r| format!("{r:?}")),
        "why": campaign.last_failure_reason,
        "kills": campaign.enemy_kill_count,
        "objectives": objectives,
        "game": world.get_resource::<GameState>().map(|s| format!("{s:?}")),
        "tick": world.get_resource::<SimClock>().map(|c| c.tick),
        "watch": world.get_resource::<cc_sim::record::Replay>().map(|r| json!({"agreed": r.agreed, "off": r.off, "end": r.record.end.tick, "secs": world.get_resource::<crate::watch::Watching>().map(|w| w.took)})),
        "resources": resources,
        "dialogue": dialogue,
        "texts": texts,
        "panels": panels,
        "units": units,
        "map": world.get_resource::<MapResource>().map(|m| [m.map.width, m.map.height]),
        "buildings": buildings,
        "deposits": deposits,
    })
}

fn screen(world: &mut World, pos: WorldPos) -> (Option<f32>, Option<f32>) {
    match world_to_viewport(world, pos) {
        Ok(p) => (Some(p.x.round()), Some(p.y.round())),
        Err(_) => (None, None),
    }
}
