//! Conditions a scenario waits for or asserts.
//!
//! To add one, add an arm to [`Condition`] and a matching arm to [`Condition::eval`]. An
//! evaluation reports whether the condition holds and what it saw, so a failing step can say
//! which value was wrong.

use bevy::prelude::*;
use cc_core::components::{
    AttackMoveTarget, AttackTarget, Dead, HeroIdentity, HoldPosition, MoveTarget, Owner, Position,
    UnitType,
};
use cc_core::hero::HeroId;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::SimClock;
use serde::Deserialize;

use crate::loading::LoadingTracker;
use crate::ui::dialogue::DialogueState;

#[derive(Debug, Clone, Deserialize)]
pub enum Condition {
    /// Every tracked asset has loaded.
    LoadingDone,
    /// The campaign is in this phase.
    Phase(CampaignPhase),
    /// The loaded mission has this id.
    MissionId(String),
    /// This mission flag is set.
    Flag(String),
    /// This persistent campaign flag is set.
    PersistentFlag(String),
    /// A dialogue is on screen.
    DialogueActive,
    /// The dialogue line on screen ("Speaker: text") contains this string.
    DialogueContains(String),
    /// Some visible text (UI or world) contains this string.
    TextVisible(String),
    /// Some instance of this hero stands within `radius` tiles of (x, y).
    HeroNear(HeroId, i32, i32, f32),
    /// The simulation has reached this tick.
    SimTick(u64),
    /// A mission counter (explore scenes keep theirs here; unset = 0) compares true.
    Counter { name: String, op: cc_core::mission::CmpOp, value: i64 },
    /// A persistent campaign counter (`"dream_strait.failures"`; unset = 0) compares true.
    PersistentCounter { name: String, op: cc_core::mission::CmpOp, value: i64 },
    /// At least `at_least` living units of `player` carry this order.
    UnitsWith { player: u8, order: Order, at_least: u32 },
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

/// The order a unit carries, read from its components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Order {
    Moving,
    AttackMoving,
    Attacking,
    Holding,
    /// None of the above.
    Idle,
    /// Any order, idle included: counts every living unit.
    Any,
}

/// Result of evaluating a condition: whether it holds, and the values it looked at.
#[derive(Debug, Clone)]
pub struct Observation {
    pub holds: bool,
    pub observed: String,
}

impl Observation {
    fn new(holds: bool, observed: impl Into<String>) -> Self {
        Self {
            holds,
            observed: observed.into(),
        }
    }
}

impl Condition {
    pub fn eval(&self, world: &mut World) -> Observation {
        match self {
            Condition::LoadingDone => match world.get_resource::<LoadingTracker>() {
                Some(t) => Observation::new(
                    t.complete,
                    format!("loading complete={} ({} assets tracked)", t.complete, t.assets.len()),
                ),
                None => Observation::new(false, "no LoadingTracker"),
            },
            Condition::Phase(want) => with_campaign(world, |c| {
                Observation::new(c.phase == *want, format!("phase={:?}", c.phase))
            }),
            Condition::MissionId(want) => with_campaign(world, |c| {
                let id = c.current_mission.as_ref().map(|m| m.id.as_str());
                Observation::new(id == Some(want.as_str()), format!("mission={id:?}"))
            }),
            Condition::Flag(flag) => with_campaign(world, |c| {
                Observation::new(c.flags.contains(flag), format!("flags={}", sorted(&c.flags)))
            }),
            Condition::PersistentFlag(flag) => with_campaign(world, |c| {
                let flags = &c.persistent.flags;
                Observation::new(flags.contains(flag), format!("persistent flags={}", sorted(flags)))
            }),
            Condition::DialogueActive => match world.get_resource::<DialogueState>() {
                Some(d) => Observation::new(d.active, format!("dialogue active={}", d.active)),
                None => Observation::new(false, "no DialogueState"),
            },
            Condition::DialogueContains(needle) => match world.get_resource::<DialogueState>() {
                Some(d) => {
                    let line = d
                        .queue
                        .get(d.current_index)
                        .filter(|_| d.active)
                        .map(|l| format!("{}: {}", l.speaker, l.text));
                    let holds = line.as_ref().is_some_and(|l| l.contains(needle.as_str()));
                    Observation::new(holds, format!("dialogue line={line:?}"))
                }
                None => Observation::new(false, "no DialogueState"),
            },
            Condition::TextVisible(needle) => {
                let texts = visible_texts(world);
                let holds = texts.iter().any(|t| t.contains(needle.as_str()));
                Observation::new(holds, format!("visible texts={}", list(&texts, 40)))
            }
            Condition::HeroNear(hero, x, y, radius) => {
                let mut q = world.query_filtered::<(&HeroIdentity, &Position), Without<Dead>>();
                let spots: Vec<(i32, i32, f32)> = q
                    .iter(world)
                    .filter(|(h, _)| h.hero_id == *hero)
                    .map(|(_, p)| {
                        let g = p.world.to_grid();
                        let d = (((g.x - x).pow(2) + (g.y - y).pow(2)) as f32).sqrt();
                        (g.x, g.y, d)
                    })
                    .collect();
                let holds = spots.iter().any(|&(_, _, d)| d <= *radius);
                let at: Vec<String> = spots
                    .iter()
                    .map(|(gx, gy, d)| format!("({gx},{gy}) dist {d:.1}"))
                    .collect();
                Observation::new(holds, format!("{hero:?} at [{}]", at.join(", ")))
            }
            Condition::Counter { name, op, value } => {
                match world.get_resource::<cc_sim::campaign::state::CampaignState>() {
                    Some(c) => {
                        let v = c.counters.get(name).copied().unwrap_or(0);
                        Observation::new(op.compare(v, *value), format!("{name}={v}"))
                    }
                    None => Observation::new(false, "no CampaignState"),
                }
            }
            Condition::PersistentCounter { name, op, value } => with_campaign(world, |c| {
                let v = c.persistent.counter(name);
                Observation::new(op.compare(v, *value), format!("persistent {name}={v}"))
            }),
            Condition::SimTick(n) => match world.get_resource::<SimClock>() {
                Some(c) => Observation::new(c.tick >= *n, format!("tick={}", c.tick)),
                None => Observation::new(false, "no SimClock"),
            },
            Condition::UnitsWith {
                player,
                order,
                at_least,
            } => {
                let mut q = world
                    .query_filtered::<(EntityRef, &Owner), (With<UnitType>, Without<Dead>)>();
                let mut total = 0;
                let mut matching = 0;
                for (unit, owner) in q.iter(world) {
                    if owner.player_id != *player {
                        continue;
                    }
                    total += 1;
                    if *order == Order::Any || order_of(&unit) == *order {
                        matching += 1;
                    }
                }
                Observation::new(
                    matching >= *at_least,
                    format!("player {player}: {matching} of {total} units {order:?}"),
                )
            }
            Condition::Not(inner) => {
                let o = inner.eval(world);
                Observation::new(!o.holds, format!("not({})", o.observed))
            }
            Condition::All(all) => {
                let obs: Vec<Observation> = all.iter().map(|c| c.eval(world)).collect();
                Observation::new(obs.iter().all(|o| o.holds), joined(&obs))
            }
            Condition::Any(any) => {
                let obs: Vec<Observation> = any.iter().map(|c| c.eval(world)).collect();
                Observation::new(obs.iter().any(|o| o.holds), joined(&obs))
            }
        }
    }
}

fn with_campaign(world: &World, f: impl FnOnce(&CampaignState) -> Observation) -> Observation {
    match world.get_resource::<CampaignState>() {
        Some(c) => f(c),
        None => Observation::new(false, "no CampaignState"),
    }
}

fn order_of(unit: &EntityRef) -> Order {
    if unit.contains::<HoldPosition>() {
        Order::Holding
    } else if unit.contains::<AttackMoveTarget>() {
        Order::AttackMoving
    } else if unit.contains::<AttackTarget>() {
        Order::Attacking
    } else if unit.contains::<MoveTarget>() {
        Order::Moving
    } else {
        Order::Idle
    }
}

fn sorted(set: &std::collections::HashSet<String>) -> String {
    let mut v: Vec<&String> = set.iter().collect();
    v.sort();
    format!("{v:?}")
}

fn list(items: &[String], max: usize) -> String {
    let shown: Vec<&String> = items.iter().take(max).collect();
    let more = items.len().saturating_sub(max);
    if more > 0 {
        format!("{shown:?} (+{more} more)")
    } else {
        format!("{shown:?}")
    }
}

fn joined(obs: &[Observation]) -> String {
    obs.iter()
        .map(|o| format!("[{}] {}", if o.holds { "ok" } else { "no" }, o.observed))
        .collect::<Vec<_>>()
        .join("; ")
}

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

fn visible_texts(world: &mut World) -> Vec<String> {
    visible_text_nodes(world).into_iter().map(|t| t.text).collect()
}

fn opaque(color: Option<&TextColor>) -> bool {
    color.is_none_or(|c| c.0.alpha() > 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::components::UnitKind;
    use cc_core::coords::{GridPos, WorldPos};
    use cc_core::mission::DialogueLine;

    fn world() -> World {
        let mut world = World::new();
        world.insert_resource(CampaignState::default());
        world.insert_resource(DialogueState::default());
        world.insert_resource(SimClock { tick: 40 });
        world.insert_resource(LoadingTracker::default());
        world
    }

    fn eval(world: &mut World, ron: &str) -> Observation {
        let c: Condition = ron::from_str(ron).unwrap();
        c.eval(world)
    }

    #[test]
    fn campaign_conditions_report_observed_values() {
        let mut w = world();
        {
            let mut c = w.resource_mut::<CampaignState>();
            c.phase = CampaignPhase::Briefing;
            c.flags.insert("met_rex".into());
            c.persistent.flags.insert("saw_tv".into());
        }
        let o = eval(&mut w, "Phase(InMission)");
        assert!(!o.holds);
        assert_eq!(o.observed, "phase=Briefing");
        assert!(eval(&mut w, "Phase(Briefing)").holds);
        assert!(eval(&mut w, "Flag(\"met_rex\")").holds);
        assert!(!eval(&mut w, "Flag(\"saw_tv\")").holds);
        assert!(eval(&mut w, "PersistentFlag(\"saw_tv\")").holds);
        let o = eval(&mut w, "MissionId(\"dream_office\")");
        assert!(!o.holds);
        assert_eq!(o.observed, "mission=None");
        assert!(eval(&mut w, "SimTick(40)").holds);
        assert_eq!(eval(&mut w, "SimTick(41)").observed, "tick=40");
        assert!(!eval(&mut w, "LoadingDone").holds);
        w.resource_mut::<LoadingTracker>().complete = true;
        assert!(eval(&mut w, "LoadingDone").holds);
    }

    #[test]
    fn combinators_compose_and_explain() {
        let mut w = world();
        assert!(eval(&mut w, "Not(DialogueActive)").holds);
        assert!(eval(&mut w, "All([SimTick(1), Not(DialogueActive)])").holds);
        let o = eval(&mut w, "All([SimTick(1), DialogueActive])");
        assert!(!o.holds);
        assert_eq!(o.observed, "[ok] tick=40; [no] dialogue active=false");
        assert!(eval(&mut w, "Any([SimTick(99), SimTick(2)])").holds);
        assert!(!eval(&mut w, "Any([])").holds);
        assert!(eval(&mut w, "All([])").holds);
    }

    #[test]
    fn dialogue_contains_reads_the_line_on_screen() {
        let mut w = world();
        {
            let mut d = w.resource_mut::<DialogueState>();
            d.active = true;
            for text in ["First line", "Second line"] {
                d.queue.push(DialogueLine {
                    speaker: "Kell".into(),
                    text: text.into(),
                    voice_style: cc_core::mission::VoiceStyle::Normal,
                    portrait: String::new(),
                });
            }
            d.current_index = 1;
        }
        assert!(eval(&mut w, "DialogueContains(\"Kell: Second\")").holds);
        let o = eval(&mut w, "DialogueContains(\"First\")");
        assert!(!o.holds);
        assert_eq!(o.observed, "dialogue line=Some(\"Kell: Second line\")");
        w.resource_mut::<DialogueState>().active = false;
        assert!(!eval(&mut w, "DialogueContains(\"Second\")").holds);
    }

    #[test]
    fn hero_near_uses_the_closest_instance() {
        let mut w = world();
        for (x, y) in [(10, 10), (40, 30)] {
            w.spawn((
                HeroIdentity {
                    hero_id: HeroId::KellFisher,
                    mission_critical: false,
                },
                Position {
                    world: WorldPos::from_grid(GridPos::new(x, y)),
                },
            ));
        }
        assert!(eval(&mut w, "HeroNear(KellFisher, 41, 31, 2)").holds);
        let o = eval(&mut w, "HeroNear(KellFisher, 20, 10, 3)");
        assert!(!o.holds);
        assert!(o.observed.contains("(10,10) dist 10.0"), "{}", o.observed);
        assert!(!eval(&mut w, "HeroNear(RexHarmon, 10, 10, 50)").holds);
    }

    #[test]
    fn units_with_counts_orders_of_living_units_per_player() {
        let mut w = world();
        let unit = |player| {
            (
                UnitType {
                    kind: UnitKind::Chonk,
                },
                Owner { player_id: player },
            )
        };
        w.spawn((unit(0), HoldPosition));
        w.spawn((unit(0), HoldPosition, Dead));
        w.spawn(unit(0));
        w.spawn((unit(1), HoldPosition));
        let o = eval(&mut w, "UnitsWith(player: 0, order: Holding, at_least: 2)");
        assert!(!o.holds);
        assert_eq!(o.observed, "player 0: 1 of 2 units Holding");
        assert!(eval(&mut w, "UnitsWith(player: 0, order: Idle, at_least: 1)").holds);
        assert!(eval(&mut w, "UnitsWith(player: 1, order: Holding, at_least: 1)").holds);
        assert!(eval(&mut w, "UnitsWith(player: 0, order: Any, at_least: 2)").holds);
        assert!(!eval(&mut w, "UnitsWith(player: 0, order: Any, at_least: 3)").holds);
    }

    #[test]
    fn text_visible_skips_hidden_and_faded_text_and_reads_spans() {
        let mut w = world();
        let laid_out = || ComputedNode {
            size: Vec2::new(80.0, 20.0),
            ..default()
        };
        w.spawn((Text::new("SESSION 1/20"), laid_out(), InheritedVisibility::VISIBLE));
        w.spawn((Text::new("hidden words"), laid_out(), InheritedVisibility::HIDDEN));
        w.spawn((Text::new("unlaid words"), InheritedVisibility::VISIBLE));
        w.spawn((
            Text::new("faded words"),
            laid_out(),
            InheritedVisibility::VISIBLE,
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
        ));
        w.spawn((Text::new("Press F to "), laid_out(), InheritedVisibility::VISIBLE))
            .with_children(|p| {
                p.spawn(TextSpan::new("Work"));
            });
        assert!(eval(&mut w, "TextVisible(\"SESSION 1/20\")").holds);
        assert!(eval(&mut w, "TextVisible(\"Press F to Work\")").holds);
        assert!(!eval(&mut w, "TextVisible(\"hidden\")").holds);
        assert!(!eval(&mut w, "TextVisible(\"unlaid\")").holds);
        let o = eval(&mut w, "TextVisible(\"faded\")");
        assert!(!o.holds);
        assert!(o.observed.contains("SESSION 1/20"), "{}", o.observed);
        assert!(!o.observed.contains("faded"), "{}", o.observed);
    }
}
