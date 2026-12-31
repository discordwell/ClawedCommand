//! Skirmish: pick who to fight and how hard, then one base each against the
//! built-in AI. Also its end screen.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map_format::SpawnPoint;
use cc_core::unit_stats::base_stats;
use cc_sim::ai::fsm::{AiDifficulty, AiState, faction_map, faction_personality};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{GameState, MapResource, PlayerResources, SpawnPositions};

use crate::LOCAL_PLAYER;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};

/// The skirmish the player picked last; PLAY AGAIN starts it anew.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SkirmishSetup {
    pub enemy: Faction,
    pub difficulty: AiDifficulty,
}

impl Default for SkirmishSetup {
    fn default() -> Self {
        Self { enemy: Faction::TheClawed, difficulty: AiDifficulty::Easy }
    }
}

/// Whether the picker is open (over the title screen).
#[derive(Resource, Default)]
pub struct SkirmishMenuOpen(pub bool);

struct Opponent {
    faction: Faction,
    portrait: &'static str,
    name: &'static str,
    line: &'static str,
}

const OPPONENTS: [Opponent; 5] = [
    Opponent {
        faction: Faction::TheClawed,
        portrait: "hero_thimble",
        name: "THE CLAWED",
        line: "Mice. So many mice.",
    },
    Opponent {
        faction: Faction::SeekersOfTheDeep,
        portrait: "hero_mother_granite",
        name: "THE SEEKERS",
        line: "Badgers. Slow, then sudden.",
    },
    Opponent {
        faction: Faction::TheMurder,
        portrait: "hero_rex_solstice",
        name: "THE MURDER",
        line: "Crows. They saw this coming.",
    },
    Opponent {
        faction: Faction::Llama,
        portrait: "hero_king_ringtail",
        name: "LLAMA",
        line: "Raccoons. Hide your bins.",
    },
    Opponent {
        faction: Faction::Croak,
        portrait: "hero_the_eternal",
        name: "CROAK",
        line: "Frogs. They grow back.",
    },
];

const LEVELS: [(&str, AiDifficulty); 3] = [
    ("EASY", AiDifficulty::Easy),
    ("NORMAL", AiDifficulty::Medium),
    ("HARD", AiDifficulty::Hard),
];

pub struct SkirmishPlugin;

impl Plugin for SkirmishPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkirmishSetup>()
            .init_resource::<SkirmishMenuOpen>()
            .add_systems(Startup, (spawn_menu, spawn_end_screen))
            .add_systems(Update, (update_menu, press_menu, update_end_screen, press_end_screen));
    }
}

// ---------------------------------------------------------------------------
// The bases
// ---------------------------------------------------------------------------

/// The unit each side starts with beside its workers: the first fighter its
/// barracks train.
fn first_fighter(faction: Faction) -> UnitKind {
    match faction {
        Faction::CatGpt | Faction::Neutral => UnitKind::Nuisance,
        Faction::TheClawed => UnitKind::Swarmer,
        Faction::SeekersOfTheDeep => UnitKind::Dustclaw,
        Faction::TheMurder => UnitKind::Rookclaw,
        Faction::Llama => UnitKind::Bandit,
        Faction::Croak => UnitKind::Leapfrog,
    }
}

/// Give the AI its side's buildings and temper, and every spawn point an HQ,
/// four workers and two fighters. Pictures follow by themselves
/// (`spawn_unit_visuals`, `spawn_building_visuals`).
pub fn spawn_bases(
    In(spawn_points): In<Vec<SpawnPoint>>,
    mut commands: Commands,
    setup: Res<SkirmishSetup>,
    map: Res<MapResource>,
    mut ai: ResMut<AiState>,
    mut resources: ResMut<PlayerResources>,
    mut spawns: ResMut<SpawnPositions>,
) {
    ai.difficulty = setup.difficulty;
    ai.profile = faction_personality(setup.enemy);
    ai.fmap = faction_map(setup.enemy);

    for spawn in spawn_points {
        let faction = if spawn.player == LOCAL_PLAYER { Faction::CatGpt } else { setup.enemy };
        let sides = faction_map(faction);
        let base = GridPos::new(spawn.pos.0, spawn.pos.1);
        let owner = Owner { player_id: spawn.player };
        spawns.positions.push((spawn.player, base));

        let hq = building_stats(sides.hq);
        commands.spawn((
            Position { world: WorldPos::from_grid(base) },
            Velocity::zero(),
            GridCell { pos: base },
            owner,
            Building { kind: sides.hq },
            Health { current: hq.health, max: hq.health },
            Producer,
            ProductionQueue::default(),
        ));

        let fighter = first_fighter(faction);
        let mut supply = 0;
        for (dx, dy, kind) in [
            (1, 0, sides.worker),
            (0, 1, sides.worker),
            (-1, 0, sides.worker),
            (0, -1, sides.worker),
            (1, 1, fighter),
            (-1, 1, fighter),
        ] {
            let at = GridPos::new(base.x + dx, base.y + dy);
            if !map.map.is_passable(at) {
                continue;
            }
            supply += 1;
            let stats = base_stats(kind);
            commands.spawn((
                Position { world: WorldPos::from_grid(at) },
                Velocity::zero(),
                GridCell { pos: at },
                owner,
                UnitType { kind },
                Health { current: stats.health, max: stats.health },
                MovementSpeed { speed: stats.speed },
                AttackStats {
                    damage: stats.damage,
                    range: stats.range,
                    attack_speed: stats.attack_speed,
                    cooldown_remaining: 0,
                },
                AttackTypeMarker { attack_type: stats.attack_type },
            ));
        }
        if let Some(player) = resources.players.get_mut(spawn.player as usize) {
            player.supply_cap += hq.supply_provided;
            player.supply = supply;
        }
    }
}

// ---------------------------------------------------------------------------
// The picker
// ---------------------------------------------------------------------------

const PANEL: Color = Color::srgba(0.12, 0.16, 0.22, 0.92);
const PANEL_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.96);
const ACCENT: Color = Color::srgb(0.45, 0.85, 0.78);
const PALE: Color = Color::srgb(0.92, 0.94, 0.96);

#[derive(Component)]
struct MenuRoot;

#[derive(Component, Clone, Copy)]
enum MenuButton {
    Fight(usize),
    Level(usize),
    Back,
}

fn label(text: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextColor(color), TextFont { font_size: size, ..default() })
}

fn spawn_menu(mut commands: Commands, assets: Res<AssetServer>) {
    commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(18.0),
                padding: UiRect::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.035, 0.05, 0.08)),
            bevy::ui::FocusPolicy::Block,
            Visibility::Hidden,
            ZIndex(160),
        ))
        .with_children(|root| {
            root.spawn(label("WHO DO YOU FIGHT?", 28.0, PALE));
            root.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                for (i, foe) in OPPONENTS.iter().enumerate() {
                    row.spawn((
                        MenuButton::Fight(i),
                        Button,
                        Node {
                            width: Val::Px(168.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(8.0),
                            padding: UiRect::all(Val::Px(12.0)),
                            border: UiRect::bottom(Val::Px(3.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderColor::all(ACCENT),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ImageNode::new(assets.load(format!("portraits/{}.png", foe.portrait))),
                            Node { width: Val::Px(120.0), height: Val::Px(120.0), ..default() },
                        ));
                        card.spawn(label(foe.name, 16.0, PALE));
                        card.spawn((
                            label(foe.line, 12.0, Color::srgb(0.62, 0.70, 0.76)),
                            TextLayout::new_with_justify(Justify::Center),
                        ));
                    });
                }
            });
            root.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
                for (i, (name, _)) in LEVELS.iter().enumerate() {
                    row.spawn(small_button(MenuButton::Level(i))).with_child(label(name, 14.0, PALE));
                }
            });
            root.spawn(small_button(MenuButton::Back)).with_child(label("BACK", 14.0, PALE));
        });
}

fn small_button(button: MenuButton) -> impl Bundle {
    (
        button,
        Button,
        Node {
            padding: UiRect::axes(Val::Px(18.0), Val::Px(9.0)),
            border: UiRect::bottom(Val::Px(3.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(Color::NONE),
    )
}

fn update_menu(
    mut open: ResMut<SkirmishMenuOpen>,
    campaign: Res<CampaignState>,
    setup: Res<SkirmishSetup>,
    mut root: Single<&mut Visibility, With<MenuRoot>>,
    mut buttons: Query<(&MenuButton, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
) {
    if open.0 && campaign.phase != CampaignPhase::MainMenu {
        open.0 = false;
    }
    let wanted = if open.0 { Visibility::Inherited } else { Visibility::Hidden };
    root.set_if_neq(wanted);
    if !open.0 {
        return;
    }
    for (button, interaction, mut color, mut border) in &mut buttons {
        color.0 = if *interaction == Interaction::None { PANEL } else { PANEL_HOVER };
        if let MenuButton::Level(i) = button {
            let chosen = LEVELS[*i].1 == setup.difficulty;
            *border = BorderColor::all(if chosen { ACCENT } else { Color::NONE });
        }
    }
}

fn press_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<SkirmishMenuOpen>,
    mut setup: ResMut<SkirmishSetup>,
    mut requests: ResMut<PendingMissionRequest>,
    pressed: Query<(&MenuButton, &Interaction), Changed<Interaction>>,
) {
    if !open.0 {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        open.0 = false;
    }
    for (button, interaction) in &pressed {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match button {
            MenuButton::Fight(i) => {
                setup.enemy = OPPONENTS[*i].faction;
                requests.set(MissionRequest::Skirmish);
            }
            MenuButton::Level(i) => setup.difficulty = LEVELS[*i].1,
            MenuButton::Back => open.0 = false,
        }
    }
}

// ---------------------------------------------------------------------------
// The end screen
// ---------------------------------------------------------------------------

#[derive(Component)]
struct EndRoot;

#[derive(Component)]
enum EndText {
    Title,
    Reason,
}

#[derive(Component, Clone, Copy)]
enum EndButton {
    Again,
    Title,
}

fn spawn_end_screen(mut commands: Commands) {
    commands
        .spawn((
            EndRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            bevy::ui::FocusPolicy::Block,
            Visibility::Hidden,
            ZIndex(130),
        ))
        .with_children(|root| {
            root.spawn((EndText::Title, label("", 48.0, PALE)));
            root.spawn((EndText::Reason, label("", 18.0, PALE)));
            root.spawn(Node {
                column_gap: Val::Px(12.0),
                margin: UiRect::top(Val::Px(12.0)),
                ..default()
            })
            .with_children(|row| {
                for (button, text) in
                    [(EndButton::Again, "PLAY AGAIN"), (EndButton::Title, "MAIN MENU")]
                {
                    row.spawn((
                        button,
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(22.0), Val::Px(12.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                    ))
                    .with_child(label(text, 16.0, PALE));
                }
            });
        });
}

fn update_end_screen(
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    setup: Res<SkirmishSetup>,
    mut root: Single<&mut Visibility, With<EndRoot>>,
    mut texts: Query<(&EndText, &mut Text, &mut TextColor)>,
) {
    // Missions end in their debrief; only a skirmish ends here.
    let winner = match *game {
        GameState::Victory { winner } if campaign.phase == CampaignPhase::Inactive => winner,
        _ => {
            root.set_if_neq(Visibility::Hidden);
            return;
        }
    };
    if !root.set_if_neq(Visibility::Inherited) {
        return;
    }
    let foe = OPPONENTS.iter().find(|o| o.faction == setup.enemy).map_or("The enemy", |o| o.name);
    let won = winner == LOCAL_PLAYER;
    for (which, mut text, mut color) in &mut texts {
        match which {
            EndText::Title => {
                text.0 = if won { "VICTORY" } else { "DEFEAT" }.into();
                color.0 = if won { Color::srgb(1.0, 0.84, 0.0) } else { Color::srgb(1.0, 0.35, 0.3) };
            }
            EndText::Reason => {
                text.0 = if won {
                    format!("{foe} lost their base.")
                } else {
                    "Your Box is gone.".into()
                };
            }
        }
    }
}

fn press_end_screen(
    mut requests: ResMut<PendingMissionRequest>,
    pressed: Query<(&EndButton, &Interaction), Changed<Interaction>>,
) {
    for (button, interaction) in &pressed {
        if *interaction == Interaction::Pressed {
            requests.set(match button {
                EndButton::Again => MissionRequest::Skirmish,
                EndButton::Title => MissionRequest::QuitToTitle,
            });
        }
    }
}
