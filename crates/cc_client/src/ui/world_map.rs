use bevy::prelude::*;

use std::collections::HashSet;

use cc_core::mission::{MissionCategory, MissionDefinition};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use crate::mission_loader::{MissionRequest, PendingMissionRequest};

use super::campaign_menu::AvailableMissions;
use super::cinematic::{act_display_name, faction_accent_color};
use super::kit;

/// Marker for the world map root overlay.
#[derive(Component)]
pub struct WorldMapRoot;

/// Marker for a mission node button.
#[derive(Component)]
pub struct MissionNode {
    pub mission_id: String,
    pub unlocked: bool,
}

/// Marker for the back button.
#[derive(Component)]
pub struct WorldMapBackButton;

/// Marker for the progress text.
#[derive(Component)]
pub struct WorldMapProgress;

/// Marker for the world map content area (to track if spawned).
#[derive(Component)]
pub struct WorldMapContent;

/// Marker for act column entities (cleaned up on rebuild).
#[derive(Component)]
pub struct ActColumn;

pub fn spawn_world_map(mut commands: Commands) {
    commands
        .spawn((
            WorldMapRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                padding: UiRect::all(Val::Px(16.0)),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            kit::Scrolls,
            BackgroundColor(Color::srgba(0.03, 0.03, 0.06, 0.97)),
            Visibility::Hidden,
            ZIndex(90),
        ))
        .with_children(|parent| {
            parent.spawn(kit::label("CAMPAIGN", 26.0, kit::INK));
            // One card per act, two beside each other.
            parent.spawn((
                WorldMapContent,
                Node {
                    width: Val::Percent(100.0),
                    max_width: Val::Px(1120.0),
                    flex_wrap: FlexWrap::Wrap,
                    align_content: AlignContent::FlexStart,
                    column_gap: Val::Px(14.0),
                    row_gap: Val::Px(14.0),
                    flex_grow: 1.0,
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            parent.spawn((
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    width: Val::Percent(100.0),
                    max_width: Val::Px(1080.0),
                    ..default()
                },
                children![
                    kit::button(WorldMapBackButton, "BACK", kit::PLAIN),
                    (WorldMapProgress, kit::label("", 14.0, kit::FAINT)),
                ],
            ));
        });
}

/// One entry on the world map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapNode {
    /// Mission started when the node is clicked.
    pub mission_id: String,
    pub label: String,
    pub unlocked: bool,
    pub completed: bool,
}

/// One column of the world map (an act, or a group).
#[derive(Debug, Clone, PartialEq)]
pub struct MapColumn {
    pub header: String,
    /// Act used for the accent color.
    pub accent_act: u32,
    pub nodes: Vec<MapNode>,
}

/// `CC_UNLOCK_ALL=1` unlocks every mission (testing).
fn unlock_all_from_env() -> bool {
    std::env::var("CC_UNLOCK_ALL").is_ok_and(|v| v == "1")
}

/// A mission is unlocked when it is completed, when nothing leads to it (the
/// prologue and side missions), or when any mission leading to it is completed.
pub fn is_unlocked(
    mission_id: &str,
    all_missions: &[MissionDefinition],
    completed: &HashSet<String>,
    unlock_all: bool,
) -> bool {
    if unlock_all || completed.contains(mission_id) {
        return true;
    }
    let mut predecessors = all_missions
        .iter()
        .filter(|m| m.successors().contains(&mission_id))
        .peekable();
    if predecessors.peek().is_none() {
        return true;
    }
    predecessors.any(|m| completed.contains(&m.id))
}

/// Interlude chains as (head, members in order). The head is the interlude
/// mission no other interlude mission leads to.
fn interlude_chains(missions: &[MissionDefinition]) -> Vec<(&MissionDefinition, Vec<String>)> {
    let interludes: Vec<&MissionDefinition> = missions
        .iter()
        .filter(|m| m.category == MissionCategory::Interlude)
        .collect();
    let mut chains = Vec::new();
    for head in &interludes {
        let led_to = interludes
            .iter()
            .any(|m| m.successors().contains(&head.id.as_str()));
        if led_to {
            continue;
        }
        let mut members = vec![head.id.clone()];
        let mut cursor = *head;
        while let Some(next) = cursor.successors().first().and_then(|id| {
            interludes
                .iter()
                .find(|m| m.id == *id && !members.contains(&m.id))
        }) {
            members.push(next.id.clone());
            cursor = *next;
        }
        chains.push((*head, members));
    }
    chains
}

/// Lay out the world map: one column per act, the interlude as a single
/// entry after the mission that leads into it, and a Special Missions column.
pub fn build_world_map(
    missions: &[MissionDefinition],
    completed: &HashSet<String>,
    unlock_all: bool,
) -> Vec<MapColumn> {
    let node = |m: &MissionDefinition| MapNode {
        mission_id: m.id.clone(),
        label: m.name.clone(),
        unlocked: is_unlocked(&m.id, missions, completed, unlock_all),
        completed: completed.contains(&m.id),
    };

    let mut columns: Vec<MapColumn> = Vec::new();
    let mut story: Vec<&MissionDefinition> = missions
        .iter()
        .filter(|m| m.category == MissionCategory::Story)
        .collect();
    story.sort_by_key(|m| (m.act, m.mission_index));
    for mission in story {
        match columns.last_mut() {
            Some(col) if col.accent_act == mission.act => col.nodes.push(node(mission)),
            _ => columns.push(MapColumn {
                header: act_display_name(mission.act).to_string(),
                accent_act: mission.act,
                nodes: vec![node(mission)],
            }),
        }
    }

    // Each interlude goes right after the story mission that leads into it.
    for (head, members) in interlude_chains(missions) {
        let entry = MapNode {
            mission_id: head.id.clone(),
            label: "Interlude".to_string(),
            unlocked: is_unlocked(&head.id, missions, completed, unlock_all),
            completed: members.iter().all(|id| completed.contains(id)),
        };
        let slot = columns.iter_mut().find_map(|col| {
            col.nodes
                .iter()
                .position(|n| {
                    missions
                        .iter()
                        .find(|m| m.id == n.mission_id)
                        .is_some_and(|m| m.successors().contains(&head.id.as_str()))
                })
                .map(|i| (col, i + 1))
        });
        match slot {
            Some((col, index)) => col.nodes.insert(index, entry),
            None => columns.push(MapColumn {
                header: "INTERLUDE".to_string(),
                accent_act: head.act,
                nodes: vec![entry],
            }),
        }
    }

    // A special mission in several parts (You Are a Cat: three passes and a coda) is one
    // entry: the part no other special mission leads to. It is done when every part is.
    let mut special: Vec<MapNode> = special_chains(missions)
        .into_iter()
        .map(|(head, members)| MapNode {
            completed: members.iter().all(|id| completed.contains(id)),
            ..node(head)
        })
        .collect();
    special.sort_by_key(|n| {
        missions
            .iter()
            .find(|m| m.id == n.mission_id)
            .map(|m| (m.act, m.mission_index))
    });
    if !special.is_empty() {
        columns.push(MapColumn {
            header: "SPECIAL MISSIONS".to_string(),
            accent_act: 0,
            nodes: special,
        });
    }
    columns
}

/// Special missions as (head, every part in order). The head is the special mission no
/// other special mission leads to.
fn special_chains(missions: &[MissionDefinition]) -> Vec<(&MissionDefinition, Vec<String>)> {
    let special: Vec<&MissionDefinition> = missions
        .iter()
        .filter(|m| m.category == MissionCategory::Special)
        .collect();
    let led_to = |id: &str| special.iter().any(|m| m.successors().contains(&id));
    special
        .iter()
        .filter(|m| !led_to(&m.id))
        .map(|head| {
            let mut members = vec![head.id.clone()];
            let mut cursor = *head;
            while let Some(next) = cursor.successors().iter().find_map(|id| {
                special.iter().find(|m| m.id == *id && !members.contains(&m.id))
            }) {
                members.push(next.id.clone());
                cursor = next;
            }
            (*head, members)
        })
        .collect()
}

/// Rebuild world map nodes when missions change.
pub fn update_world_map(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    available: Res<AvailableMissions>,
    mut root_vis: Query<&mut Visibility, (With<WorldMapRoot>, Without<WorldMapProgress>)>,
    content_q: Query<Entity, With<WorldMapContent>>,
    existing_nodes: Query<Entity, Or<(With<MissionNode>, With<ActColumn>)>>,
    mut progress_q: Query<&mut Text, With<WorldMapProgress>>,
    server: Option<Res<AssetServer>>,
    fit: Option<Res<kit::Fit>>,
    mut was_shown: Local<bool>,
) {
    // Two beside each other also on a phone held sideways.
    let low = fit.is_some_and(|f| f.low && !f.narrow);
    let (wide, high, face_size) =
        if low { (Val::Percent(49.2), 124.0, 96.0) } else { (Val::Px(553.0), 172.0, 136.0) };
    let show = campaign.phase == CampaignPhase::WorldMap;

    for mut vis in root_vis.iter_mut() {
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if !show {
        *was_shown = false;
        return;
    }

    let columns = build_world_map(
        &available.missions,
        &campaign.completed_missions,
        unlock_all_from_env(),
    );

    // Update progress counter
    let total: usize = columns.iter().map(|c| c.nodes.len()).sum();
    let completed: usize = columns
        .iter()
        .flat_map(|c| &c.nodes)
        .filter(|n| n.completed)
        .count();
    if let Ok(mut text) = progress_q.single_mut() {
        text.0 = format!("{completed}/{total} missions completed");
    }

    // Rebuild nodes when the map opens or its inputs change
    if *was_shown && !available.is_changed() && !campaign.is_changed() {
        return;
    }
    *was_shown = true;

    // Clear existing nodes and act columns (despawn includes children in Bevy 0.18)
    for entity in existing_nodes.iter() {
        commands.entity(entity).despawn();
    }

    let Ok(content_entity) = content_q.single() else {
        return;
    };

    // The story goes on here: the first open mission that is not done.
    let next = columns
        .iter()
        .flat_map(|c| &c.nodes)
        .find(|n| n.unlocked && !n.completed)
        .map(|n| n.mission_id.clone());

    // The prologue is the first page of act 1.
    let mut columns = columns;
    if columns.first().is_some_and(|c| c.accent_act == 0 && c.nodes.len() == 1) && columns.len() > 1 {
        let prologue = columns.remove(0);
        columns[0].nodes.splice(0..0, prologue.nodes);
    }
    for column in columns {
        let accent = faction_accent_color(column.accent_act);
        let open = column.nodes.iter().any(|n| n.unlocked);
        let done = column.nodes.iter().filter(|n| n.completed).count();
        let face = match &server {
            Some(server) => ImageNode {
                image: server.load(format!("portraits/{}.png", host(column.accent_act))),
                // Who is still to come is only a shape.
                color: if open { Color::WHITE } else { Color::srgb(0.22, 0.26, 0.34) },
                ..default()
            },
            None => ImageNode::default(),
        };
        let card = commands
            .spawn((
                ActColumn,
                Node {
                    width: wide,
                    max_width: Val::Percent(100.0),
                    min_height: Val::Px(high),
                    column_gap: Val::Px(14.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    border: UiRect::left(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(if open { kit::BUTTON } else { kit::BUTTON.with_alpha(0.4) }),
                BorderColor::all(if open { accent } else { LOCKED.idle }),
            ))
            .with_child((
                kit::WideOnly,
                face,
                Node { width: Val::Px(face_size), height: Val::Px(face_size), flex_shrink: 0.0, ..default() },
            ))
            .with_children(|card| {
                card.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(9.0),
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    ..default()
                })
                .with_children(|page| {
                    page.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|head| {
                        let ink = if open { accent } else { kit::FAINT };
                        head.spawn(kit::label(column.header.clone(), 15.0, ink));
                        let count = format!("{done}/{}", column.nodes.len());
                        head.spawn(kit::label(count, 13.0, kit::FAINT));
                    });
                    page.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(7.0),
                        row_gap: Val::Px(7.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for (i, map_node) in column.nodes.iter().enumerate() {
                            let is_next = next.as_ref() == Some(&map_node.mission_id);
                            spawn_mission(row, map_node, i, is_next, accent);
                        }
                    });
                });
            })
            .id();
        commands.entity(content_entity).add_child(card);
    }
}

/// Who stands for an act: its host.
fn host(act: u32) -> &'static str {
    match act {
        1 => "hero_felix_nine",
        2 => "hero_mother_granite",
        3 => "hero_rex_solstice",
        4 => "hero_king_ringtail",
        5 => "hero_the_eternal",
        _ => "hero_flicker",
    }
}

fn spawn_mission(
    row: &mut ChildSpawnerCommands,
    map_node: &MapNode,
    i: usize,
    is_next: bool,
    accent: Color,
) {
    let (shades, ink) = match (map_node.completed, map_node.unlocked) {
        _ if is_next => (kit::MAIN, kit::INK),
        (true, _) => (kit::PLAIN, kit::FAINT),
        (_, true) => (kit::PLAIN, kit::INK),
        _ => (LOCKED, Color::srgb(0.35, 0.38, 0.42)),
    };
    // What is still closed says only that there is more.
    let text = if map_node.unlocked { map_node.label.clone() } else { (i + 1).to_string() };
    row.spawn((
        MissionNode { mission_id: map_node.mission_id.clone(), unlocked: map_node.unlocked },
        Button,
        shades,
        Node {
            padding: UiRect::axes(Val::Px(11.0), Val::Px(6.0)),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(shades.idle),
        BorderColor::all(match (map_node.completed, map_node.unlocked) {
            (true, _) => accent.with_alpha(0.35),
            (_, true) => accent,
            _ => Color::NONE,
        }),
    ))
    .with_child(kit::label(text, 14.0, ink));
}

const LOCKED: kit::Shades = kit::Shades {
    idle: Color::srgba(0.1, 0.1, 0.12, 0.6),
    hover: Color::srgba(0.1, 0.1, 0.12, 0.6),
};

/// Handle world map interactions: click an unlocked mission node to start it.
pub fn world_map_interaction(
    mut campaign: ResMut<CampaignState>,
    mut requests: ResMut<PendingMissionRequest>,
    node_interactions: Query<(&MissionNode, &Interaction), Changed<Interaction>>,
    back_interactions: Query<(&WorldMapBackButton, &Interaction), Changed<Interaction>>,
) {
    if campaign.phase != CampaignPhase::WorldMap {
        return;
    }
    for (_, interaction) in back_interactions.iter() {
        if *interaction == Interaction::Pressed {
            campaign.phase = CampaignPhase::MainMenu;
        }
    }

    for (node, interaction) in node_interactions.iter() {
        if *interaction == Interaction::Pressed && node.unlocked {
            requests.set(MissionRequest::start_id(node.mission_id.clone()));
        }
    }
}

/// Handle Escape key to go back from world map.
pub fn world_map_input(keys: Res<ButtonInput<KeyCode>>, mut campaign: ResMut<CampaignState>) {
    if campaign.phase != CampaignPhase::WorldMap {
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        campaign.phase = CampaignPhase::MainMenu;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::mission::*;

    fn mission(id: &str, act: u32, index: u32, next: NextMission) -> MissionDefinition {
        MissionDefinition {
            id: id.into(),
            name: id.into(),
            act,
            mission_index: index,
            next_mission: next,
            ..Default::default()
        }
    }

    fn fixed(id: &str) -> NextMission {
        NextMission::Fixed(id.into())
    }

    fn chain() -> Vec<MissionDefinition> {
        let mut dream_a = mission("dream_a", 3, 14, fixed("dream_b"));
        dream_a.category = MissionCategory::Interlude;
        let mut dream_b = mission("dream_b", 3, 15, fixed("m4"));
        dream_b.category = MissionCategory::Interlude;
        let mut side = mission("side", 2, 9, NextMission::None);
        side.category = MissionCategory::Special;
        vec![
            mission("prologue", 0, 0, fixed("m1")),
            mission("m1", 1, 1, fixed("m3")),
            mission("m3", 3, 13, fixed("dream_a")),
            dream_a,
            dream_b,
            mission("m4", 4, 14, NextMission::None),
            side,
        ]
    }

    #[test]
    fn progression_gates_missions() {
        let missions = chain();
        let mut done = HashSet::new();
        assert!(is_unlocked("prologue", &missions, &done, false));
        assert!(!is_unlocked("m1", &missions, &done, false));
        assert!(is_unlocked("side", &missions, &done, false), "nothing leads to it");
        done.insert("prologue".to_string());
        assert!(is_unlocked("m1", &missions, &done, false));
        assert!(!is_unlocked("m3", &missions, &done, false));
        assert!(is_unlocked("m4", &missions, &HashSet::new(), true), "CC_UNLOCK_ALL");
    }

    #[test]
    fn interlude_is_one_entry_after_its_story_mission() {
        let columns = build_world_map(&chain(), &HashSet::new(), false);
        let act3 = columns.iter().find(|c| c.accent_act == 3).unwrap();
        let ids: Vec<&str> = act3.nodes.iter().map(|n| n.mission_id.as_str()).collect();
        assert_eq!(ids, ["m3", "dream_a"]);
        assert_eq!(act3.nodes[1].label, "Interlude");
        let all: Vec<&str> = columns
            .iter()
            .flat_map(|c| &c.nodes)
            .map(|n| n.mission_id.as_str())
            .collect();
        assert!(!all.contains(&"dream_b"), "chain members are not separate nodes");
        let special = columns.last().unwrap();
        assert_eq!(special.header, "SPECIAL MISSIONS");
        assert_eq!(special.nodes[0].mission_id, "side");
    }

    #[test]
    fn a_special_mission_in_parts_is_one_entry_done_when_every_part_is() {
        let mut missions = chain();
        let mut part = |id: &str, index: u32, next: NextMission| {
            let mut m = mission(id, 4, index, next);
            m.category = MissionCategory::Special;
            missions.push(m);
        };
        part("cat_1", 18, fixed("cat_2"));
        part("cat_2", 19, fixed("cat_coda"));
        part("cat_coda", 20, fixed("m4"));
        let special_of = |done: &HashSet<String>| {
            build_world_map(&missions, done, false).last().unwrap().nodes.clone()
        };
        let nodes = special_of(&HashSet::new());
        let ids: Vec<&str> = nodes.iter().map(|n| n.mission_id.as_str()).collect();
        assert_eq!(ids, ["side", "cat_1"]);
        let mut done: HashSet<String> = ["cat_1", "cat_2"].map(String::from).into();
        assert!(!special_of(&done)[1].completed);
        done.insert("cat_coda".into());
        assert!(special_of(&done)[1].completed);
    }

    #[test]
    fn shipped_campaign_has_one_interlude_entry() {
        let missions: Vec<MissionDefinition> = crate::mission_loader::campaign_mission_ids()
            .into_iter()
            .map(|id| crate::mission_loader::load_mission_definition(&id).unwrap())
            .collect();
        let columns = build_world_map(&missions, &HashSet::new(), false);
        let nodes: Vec<&MapNode> = columns.iter().flat_map(|c| &c.nodes).collect();
        let interludes: Vec<&&MapNode> = nodes.iter().filter(|n| n.label == "Interlude").collect();
        assert_eq!(interludes.len(), 1);
        assert_eq!(interludes[0].mission_id, "dream_strait_prelude");
        for hidden in ["dream_office", "dream_lake", "dream_strait"] {
            assert!(nodes.iter().all(|n| n.mission_id != hidden), "{hidden} shown");
        }
        let unlocked: Vec<&str> = nodes
            .iter()
            .filter(|n| n.unlocked)
            .map(|n| n.mission_id.as_str())
            .collect();
        assert_eq!(unlocked, ["prologue", "act2_rat_kings_maze"]);
    }

    /// Real UI layout and real hit-testing: the shipped world map in a
    /// 1280x752 window at 2x (the client's size), the hidden title screen
    /// behind it, Bevy's UiPlugin focus system, and a mouse click at the
    /// centre of every node. Each click must start the mission under the
    /// cursor and nothing else.
    #[test]
    fn clicking_a_node_starts_that_mission() {
        use bevy::window::{PrimaryWindow, WindowResolution};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin {
                file_path: "../../assets".to_string(),
                ..default()
            })
            .add_plugins(bevy::window::WindowPlugin {
                primary_window: Some(Window {
                    resolution: WindowResolution::new(2560, 1504).with_scale_factor_override(2.0),
                    ..default()
                }),
                exit_condition: bevy::window::ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            })
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(bevy::image::ImagePlugin::default())
            .add_plugins(bevy::image::TextureAtlasPlugin)
            .add_plugins(bevy::camera::CameraPlugin)
            .init_asset::<Mesh>()
            .add_plugins(bevy::text::TextPlugin)
            .add_plugins(bevy::ui::UiPlugin)
            .init_resource::<CampaignState>()
            .init_resource::<PendingMissionRequest>()
            .init_resource::<AvailableMissions>()
            .add_systems(Startup, (spawn_world_map, crate::ui::campaign_menu::spawn_campaign_menu))
            .add_systems(Update, (update_world_map, world_map_interaction).chain());
        // bevy_render normally fills in the camera's target; there is no
        // renderer here, so give it the window's size directly.
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(2560, 1504),
            scale_factor: 2.0,
        });
        app.world_mut().spawn((Camera2d, camera));
        {
            let mut available = app.world_mut().resource_mut::<AvailableMissions>();
            for id in crate::mission_loader::all_mission_ids() {
                if !id.starts_with("demo_") {
                    available
                        .missions
                        .push(crate::mission_loader::load_mission_definition(&id).unwrap());
                }
            }
            available
                .missions
                .sort_by(|a, b| a.act.cmp(&b.act).then(a.mission_index.cmp(&b.mission_index)));
        }
        // Every mission completed, so every node is clickable.
        let all: Vec<String> = app
            .world()
            .resource::<AvailableMissions>()
            .missions
            .iter()
            .map(|m| m.id.clone())
            .collect();
        {
            let mut campaign = app.world_mut().resource_mut::<CampaignState>();
            campaign.phase = CampaignPhase::WorldMap;
            campaign.completed_missions.extend(all);
        }
        for _ in 0..3 {
            app.update();
        }

        let mut q = app.world_mut().query::<(
            &MissionNode,
            &bevy::ui::ComputedNode,
            &bevy::ui::UiGlobalTransform,
        )>();
        let nodes: Vec<(String, bool, Vec2, Vec2)> = q
            .iter(app.world())
            .map(|(n, c, t)| (n.mission_id.clone(), n.unlocked, t.translation, c.size()))
            .collect();
        assert!(nodes.len() > 20, "world map laid out: {nodes:?}");
        // No two nodes overlap.
        for (i, a) in nodes.iter().enumerate() {
            assert!(a.3.x > 10.0 && a.3.y > 10.0, "{} has no size", a.0);
            for b in &nodes[i + 1..] {
                let apart = (a.2 - b.2).abs();
                assert!(
                    apart.x * 2.0 >= a.3.x + b.3.x || apart.y * 2.0 >= a.3.y + b.3.y,
                    "{} overlaps {}",
                    a.0,
                    b.0
                );
            }
        }

        let unlocked: Vec<_> = nodes.iter().filter(|n| n.1).cloned().collect();
        assert_eq!(unlocked.len(), nodes.len(), "all unlocked");
        for (id, _, centre, _) in unlocked {
            // ComputedNode works in physical pixels, the same space as
            // the physical cursor position.
            let window = {
                let mut wq = app
                    .world_mut()
                    .query_filtered::<Entity, With<PrimaryWindow>>();
                wq.single(app.world()).unwrap()
            };
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_physical_cursor_position(Some(centre.as_dvec2()));
            app.update();
            let mouse = |state| bevy::input::mouse::MouseButtonInput {
                button: MouseButton::Left,
                state,
                window,
            };
            app.world_mut()
                .write_message(mouse(bevy::input::ButtonState::Pressed));
            app.update();
            let request = app.world_mut().resource_mut::<PendingMissionRequest>().0.take();
            match request {
                Some(MissionRequest::Start {
                    source: crate::mission_loader::MissionSource::Id(started),
                    ..
                }) => assert_eq!(started, id, "clicked {id}"),
                other => panic!("clicked {id}, got {other:?}"),
            }
            app.world_mut()
                .write_message(mouse(bevy::input::ButtonState::Released));
            app.update();
        }
    }
}
