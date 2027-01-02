//! Explore scene visuals: props, NPC figures, the F prompt with a target
//! ring, speech lines over heads, busy bar, HUD, clock tint, fade, title
//! cards and the choice prompt.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::components::Position;
use cc_core::coords::{WorldPos, depth_z};
use cc_core::explore::{ExploreScene, Marker, PromptStyle, day_night_tint};
use cc_core::mission::{Asker, Mood};
use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::npc::{ExploreNpc, LookPicture};
use super::pointer::PersonId;
use super::{ExploreEntity, ExploreScenes, ExploreState, iso_on, is_explore_mission};
use crate::audio::{PlaySound, Sound};
use crate::renderer::figures::{Figure, Figures, Passerby};
use crate::renderer::units::Facing;
use crate::renderer::minimap::MinimapNode;
use crate::ui::agent_chat::AgentChatRoot;
use crate::ui::kit;
use crate::ui::portraits::{self, PortraitHandles};
use crate::ui::resource_bar::ResourceBarRoot;
use crate::ui::unit_panel::UnitPanelRoot;

#[derive(Component)]
pub struct ExploreProp {
    pub id: String,
}

#[derive(Component)]
pub struct ExploreDecor(pub usize);

/// The leaf of a door, by its place in the scene's list.
#[derive(Component)]
pub struct DoorLeaf(usize);

#[derive(Component)]
pub struct FocusRing;

#[derive(Component)]
pub struct PromptNode;
#[derive(Component)]
pub struct PromptText;
/// The plate of the prompt. A click on it does what F does.
#[derive(Component)]
pub struct PromptButton;
#[derive(Component)]
pub struct BusyNode;
#[derive(Component)]
pub struct BusyLabel;
#[derive(Component)]
pub struct BusyFill;
#[derive(Component)]
pub struct HudText;
#[derive(Component)]
pub struct TintOverlay;
#[derive(Component)]
pub struct FadeOverlay;
#[derive(Component)]
pub struct CardNode;
#[derive(Component)]
pub struct CardText;
/// How to go on, once a card has been up for a moment.
#[derive(Component)]
pub struct CardHint;
#[derive(Component)]
pub struct CardImage;
#[derive(Component)]
pub struct ChoiceRoot;
#[derive(Component)]
pub struct ChoicePromptText;
/// The face of who asks.
#[derive(Component)]
pub struct ChoiceFace;
#[derive(Component)]
pub struct ChoiceButton(pub usize);
#[derive(Component)]
pub struct SayNode(pub usize);
/// The words of a line over a head, and the face before them.
#[derive(Component)]
pub struct SayText(usize);
#[derive(Component)]
pub struct SayFace(usize);

/// A thing is sorted with the people: whoever stands behind it is behind it. On the same
/// tile the person is in front. (A step of one tile is 0.01.)
const BEHIND: f32 = 0.006;

const SAY_SLOTS: usize = 6;
const SAY_WIDTH: f32 = 380.0;
const SAY_FACE: f32 = 40.0;

fn marker_color(m: &Marker) -> Color {
    Color::srgb(m.color.0, m.color.1, m.color.2)
}

fn spawn_marker(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    pos: Vec3,
    marker: &Marker,
    extra: impl Bundle,
) {
    let color = marker_color(marker);
    if marker.sign {
        // A room sign: the label on a plate, big enough to read at a glance.
        const SIZE: f32 = 15.0;
        let width = marker.label.chars().count() as f32 * SIZE * 0.62 + 14.0;
        commands
            .spawn((
                ExploreEntity,
                Mesh2d(meshes.add(Rectangle::new(width, SIZE + 9.0))),
                MeshMaterial2d(materials.add(ColorMaterial::from_color(color.with_alpha(0.9)))),
                // Before what stands in the corner it hangs in, behind who walks in front.
                Transform::from_translation(pos + Vec3::new(0.0, 22.0, 0.15)),
                Visibility::default(),
                extra,
            ))
            .with_children(|p| {
                p.spawn((
                    Text2d::new(marker.label.clone()),
                    TextColor(Color::srgb(0.95, 0.93, 0.86)),
                    TextFont {
                        font_size: SIZE,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.5),
                ));
            });
        return;
    }
    // A small sign on a post, at the place of the thing it stands for.
    const SIZE: f32 = 11.0;
    let width = marker.label.chars().count() as f32 * SIZE * 0.62 + 10.0;
    let Marker { color: (r, g, b), .. } = *marker;
    let ink = if r * 0.3 + g * 0.6 + b * 0.1 > 0.6 { Color::srgb(0.1, 0.1, 0.12) } else { Color::WHITE };
    commands
        .spawn((
            ExploreEntity,
            Mesh2d(meshes.add(Rectangle::new(2.0, 20.0))),
            MeshMaterial2d(materials.add(ColorMaterial::from_color(Color::srgb(0.2, 0.2, 0.23)))),
            Transform::from_translation(pos + Vec3::new(0.0, 6.0, 0.0)),
            Visibility::default(),
            extra,
        ))
        .with_children(|p| {
            p.spawn((
                Mesh2d(meshes.add(Rectangle::new(width, SIZE + 7.0))),
                MeshMaterial2d(materials.add(ColorMaterial::from_color(color))),
                Transform::from_xyz(0.0, 16.0, 0.1),
            ));
            p.spawn((
                Text2d::new(marker.label.clone()),
                TextColor(ink),
                TextFont {
                    font_size: SIZE,
                    ..default()
                },
                Transform::from_xyz(0.0, 16.0, 0.5),
            ));
        });
}

/// Props, decor, NPC figures and the focus ring.
pub fn spawn_scene(
    commands: &mut Commands,
    scene: &ExploreScene,
    map: &cc_core::map::GameMap,
    asset_server: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    figures: Option<&Figures>,
) {
    for it in &scene.interactables {
        let world = WorldPos::from_grid(it.pos);
        let p = iso_on(map, world);
        let z = depth_z(world) - BEHIND;
        let sprite = it
            .sprite
            .as_ref()
            .filter(|s| crate::content::asset_exists(s));
        match sprite {
            Some(path) => {
                commands.spawn((
                    ExploreEntity,
                    ExploreProp { id: it.id.clone() },
                    Sprite {
                        image: asset_server.load(path.clone()),
                        ..default()
                    },
                    Transform::from_xyz(p.x, p.y + 8.0, z).with_scale(Vec3::splat(it.sprite_scale)),
                    Visibility::default(),
                ));
            }
            None => {
                let marker = it.marker.clone().unwrap_or(Marker {
                    color: (0.55, 0.55, 0.6),
                    label: it.prompt.clone(),
                    sign: false,
                });
                spawn_marker(
                    commands,
                    meshes,
                    materials,
                    Vec3::new(p.x, p.y, z),
                    &marker,
                    ExploreProp { id: it.id.clone() },
                );
            }
        }
    }

    for (i, d) in scene.decor.iter().enumerate() {
        let world = WorldPos::from_grid(d.pos);
        let p = iso_on(map, world);
        // Later ones lie on earlier ones, such as a cup on a desk.
        let z = depth_z(world) - BEHIND + i as f32 * 1e-5 - if d.flat { 3.0 } else { 0.0 };
        let sprite = d
            .sprite
            .as_ref()
            .filter(|s| crate::content::asset_exists(s));
        if let Some(path) = sprite {
            let tint = d.tint.map(|t| Color::srgba(t.0, t.1, t.2, t.3)).unwrap_or(Color::WHITE);
            commands.spawn((
                ExploreEntity,
                ExploreDecor(i),
                Sprite {
                    image: asset_server.load(path.clone()),
                    color: tint,
                    ..default()
                },
                Transform::from_xyz(p.x, p.y + 6.0, z).with_scale(Vec3::splat(d.scale)),
                Visibility::default(),
            ));
        } else if let Some(marker) = &d.marker {
            spawn_marker(commands, meshes, materials, Vec3::new(p.x, p.y, z), marker, ExploreDecor(i));
        }
    }

    for (i, door) in scene.doors.iter().enumerate() {
        let world = WorldPos::from_grid(door.tiles[0]);
        let p = iso_on(map, world);
        commands.spawn((
            ExploreEntity,
            DoorLeaf(i),
            Sprite { image: asset_server.load(door.sprite.clone()), ..default() },
            // In its frame, which is a piece of decor on the same tile.
            Transform::from_xyz(p.x, p.y + 6.0, depth_z(world) - BEHIND + 1e-3).with_scale(Vec3::splat(0.5)),
            Visibility::Hidden,
        ));
    }

    let body = meshes.add(Capsule2d::new(5.0, 12.0));
    let head = meshes.add(Circle::new(4.5));
    let shadow = meshes.add(Ellipse::new(9.0, 4.0));
    let skin = materials.add(ColorMaterial::from_color(Color::srgb(0.86, 0.70, 0.56)));
    let shadow_mat = materials.add(ColorMaterial::from_color(Color::srgba(0.0, 0.0, 0.0, 0.35)));
    for (i, npc) in scene.npcs.iter().enumerate() {
        let sprite = npc
            .sprite
            .as_ref()
            .filter(|s| crate::content::asset_exists(s));
        let (r, g, b) = npc.color.unwrap_or((0.42, 0.47, 0.33));
        let uniform = materials.add(ColorMaterial::from_color(Color::srgb(r, g, b)));
        // Who has joints walks with them; the others are a still picture.
        let puppet = sprite
            .and_then(|path| figures?.named(path.strip_suffix(".png")?).map(|n| (figures, n)))
            .and_then(|(figures, n)| Some((n, figures?.puppet_at(n).side)));
        let mut person = commands.spawn((
            ExploreEntity,
            ExploreNpc::new(npc, i as u64 + scene.seed + 1),
            PersonId(npc.id.clone()),
            Transform::default(),
            Visibility::default(),
        ));
        if let Some((puppet, side)) = puppet {
            let seed = i as u32 * 31 + 7;
            person.insert((Figure::new(puppet, seed), Passerby { size: side * npc.sprite_scale, facing: Facing { left: true, back: false } }));
        }
        person
            .with_children(|p| {
                p.spawn((
                    Mesh2d(shadow.clone()),
                    MeshMaterial2d(shadow_mat.clone()),
                    Transform::from_xyz(0.0, 0.0, -0.01),
                ));
                match sprite {
                    Some(path) => {
                        let still = puppet.is_none();
                        p.spawn((
                            LookPicture::default(),
                            Sprite {
                                image: if still { asset_server.load(path.clone()) } else { Handle::default() },
                                ..default()
                            },
                            Transform::from_xyz(0.0, 20.0, 0.0).with_scale(Vec3::splat(npc.sprite_scale)),
                            if still { Visibility::Inherited } else { Visibility::Hidden },
                        ));
                    }
                    None => {
                        p.spawn((
                            Mesh2d(body.clone()),
                            MeshMaterial2d(uniform.clone()),
                            Transform::from_xyz(0.0, 11.0, 0.0),
                        ));
                        p.spawn((
                            Mesh2d(head.clone()),
                            MeshMaterial2d(skin.clone()),
                            Transform::from_xyz(0.0, 26.0, 0.01),
                        ));
                    }
                }
                if npc.name.is_empty() {
                    return;
                }
                // A dark tag keeps the name legible over white walls and props.
                p.spawn((
                    super::stroll::NameTag,
                    Text2d::new(format!(" {} ", npc.name)),
                    TextColor(Color::srgba(0.97, 0.97, 0.88, 1.0)),
                    TextBackgroundColor(Color::srgba(0.02, 0.02, 0.05, 0.72)),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    Transform::from_xyz(0.0, if sprite.is_some() { 52.0 } else { 40.0 }, 40.0),
                ));
            });
    }

    commands.spawn((
        ExploreEntity,
        FocusRing,
        Mesh2d(meshes.add(Annulus::new(13.0, 16.0))),
        MeshMaterial2d(materials.add(ColorMaterial::from_color(Color::srgba(1.0, 0.95, 0.5, 0.85)))),
        Transform::from_xyz(0.0, 0.0, 30.0).with_scale(Vec3::new(1.6, 0.8, 1.0)),
        Visibility::Hidden,
    ));
}

fn full_screen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        right: Val::Px(0.0),
        bottom: Val::Px(0.0),
        ..default()
    }
}

/// UI nodes shared by scenes and the bare runner.
pub fn spawn_overlays(commands: &mut Commands) {
    // Clock tint and fade sit under the HUD and dialogue.
    commands.spawn((ExploreEntity, TintOverlay, full_screen(), BackgroundColor(Color::NONE), ZIndex(5)));
    commands.spawn((ExploreEntity, FadeOverlay, full_screen(), BackgroundColor(Color::NONE), ZIndex(40)));

    // Prompt: bottom centre, above the dialogue box.
    commands
        .spawn((
            ExploreEntity,
            PromptNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                bottom: Val::Px(150.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
            ZIndex(30),
        ))
        .with_children(|p| {
            p.spawn((
                PromptButton,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.02, 0.05, 0.82)),
            ))
            .with_children(|p| {
                p.spawn((
                    PromptText,
                    Text::new(""),
                    TextColor(Color::WHITE),
                    TextFont {
                        font_size: 18.0,
                        ..default()
                    },
                ));
            });
        });

    // Busy bar.
    commands
        .spawn((
            ExploreEntity,
            BusyNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                bottom: Val::Px(150.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            },
            Visibility::Hidden,
            ZIndex(30),
        ))
        .with_children(|p| {
            p.spawn((
                BusyLabel,
                Node {
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.02, 0.05, 0.82)),
                Text::new(""),
                TextColor(Color::srgb(0.95, 0.92, 0.8)),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
            ));
            p.spawn((
                Node {
                    width: Val::Px(260.0),
                    height: Val::Px(10.0),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            ))
            .with_children(|p| {
                p.spawn((
                    BusyFill,
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.95, 0.8, 0.35)),
                ));
            });
        });

    // HUD, top right.
    commands.spawn((
        ExploreEntity,
        HudText,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            right: Val::Px(14.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        Text::new(""),
        TextColor(Color::srgb(0.95, 0.93, 0.75)),
        TextFont {
            font_size: 15.0,
            ..default()
        },
        TextLayout::new_with_justify(Justify::Right),
        BackgroundColor(Color::NONE),
        ZIndex(20),
    ));

    // Speech lines over heads.
    for i in 0..SAY_SLOTS {
        commands
            .spawn((
                ExploreEntity,
                SayNode(i),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(SAY_WIDTH),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
                // Over the arrow of the goal (45), under the talk (50).
                ZIndex(47),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        padding: UiRect::new(Val::Px(6.0), Val::Px(12.0), Val::Px(6.0), Val::Px(6.0)),
                        column_gap: Val::Px(10.0),
                        align_items: AlignItems::Center,
                        max_width: Val::Px(SAY_WIDTH),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.03, 0.03, 0.06, 0.86)),
                ))
                .with_children(|p| {
                    p.spawn((
                        SayFace(i),
                        ImageNode::default(),
                        Node { width: Val::Px(SAY_FACE), height: Val::Px(SAY_FACE), flex_shrink: 0.0, ..default() },
                        portraits::PLACE,
                    ));
                    p.spawn((
                        SayText(i),
                        Node { flex_shrink: 1.0, ..default() },
                        Text::new(""),
                        TextColor(Color::srgb(0.98, 0.95, 0.85)),
                        TextFont {
                            font_size: 15.0,
                            ..default()
                        },
                    ));
                });
            });
    }

    // Title card.
    commands
        .spawn((
            ExploreEntity,
            CardNode,
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(60.0)),
                ..full_screen()
            },
            BackgroundColor(Color::BLACK),
            Visibility::Hidden,
            ZIndex(60),
        ))
        .with_children(|p| {
            p.spawn((
                CardImage,
                ImageNode::default(),
                full_screen(),
                Visibility::Hidden,
            ));
            p.spawn((
                CardText,
                Text::new(""),
                TextColor(Color::WHITE),
                // Legible over a bright picture.
                TextShadow {
                    offset: Vec2::new(3.0, 3.0),
                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                },
                TextFont {
                    font_size: 34.0,
                    ..default()
                },
                TextLayout::new_with_justify(Justify::Center),
            ));
            p.spawn((
                CardHint,
                Text::new(""),
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                TextFont { font_size: 15.0, ..default() },
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(20.0),
                    bottom: Val::Px(10.0),
                    ..default()
                },
            ));
        });

    // Choice prompt.
    commands
        .spawn((
            ExploreEntity,
            ChoiceRoot,
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..full_screen()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            Visibility::Hidden,
            ZIndex(55),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    width: Val::Percent(94.0),
                    max_width: Val::Px(560.0),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.05, 0.09, 0.96)),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    column_gap: Val::Px(14.0),
                    align_items: AlignItems::Center,
                    margin: UiRect::bottom(Val::Px(8.0)),
                    ..default()
                })
                .with_children(|p| {
                    p.spawn((
                        ChoiceFace,
                        ImageNode::default(),
                        Node {
                            width: Val::Px(64.0),
                            height: Val::Px(64.0),
                            flex_shrink: 0.0,
                            display: Display::None,
                            ..default()
                        },
                        portraits::PLACE,
                    ));
                    p.spawn((
                        ChoicePromptText,
                        Text::new(""),
                        TextColor(Color::WHITE),
                        TextFont {
                            font_size: 20.0,
                            ..default()
                        },
                        Node { flex_shrink: 1.0, ..default() },
                    ));
                });
                for i in 0..9 {
                    p.spawn((
                        ChoiceButton(i),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.15, 0.15, 0.22, 1.0)),
                    ))
                    .with_children(|p| {
                        p.spawn((
                            Text::new(""),
                            TextColor(Color::srgb(0.95, 0.95, 0.95)),
                            TextFont {
                                font_size: 17.0,
                                ..default()
                            },
                        ));
                    });
                }
                p.spawn((
                    Text::new("[1-9] or click to choose   [Up/Down + Enter]"),
                    crate::ui::kit::KeyName,
                    TextColor(Color::srgb(0.6, 0.6, 0.65)),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                ));
            });
        });
}

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Keyboard and mouse for the choice prompt.
pub fn choice_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut state: ResMut<ExploreState>,
    buttons: Query<(&Interaction, &ChoiceButton), Changed<Interaction>>,
    time: Res<Time<Real>>,
    mut up_for: Local<f32>,
) {
    let scene = state.is_scene;
    let Some(choice) = state.choice.as_mut() else {
        *up_for = 0.0;
        return;
    };
    *up_for += time.delta_secs();
    let n = choice.options.len();
    let mut pick = None;
    for (i, key) in DIGITS.iter().enumerate().take(n) {
        if keys.just_pressed(*key) {
            pick = Some(i);
        }
    }
    // Letters belong to whoever types. In a scene nobody does.
    let pressed = |arrow, letter| keys.just_pressed(arrow) || scene && keys.just_pressed(letter);
    if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
        choice.selected = Some(choice.selected.map_or(0, |i| (i + 1) % n));
    }
    if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
        choice.selected = Some(choice.selected.map_or(n - 1, |i| (i + n - 1) % n));
    }
    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    if enter && *up_for > 0.8 {
        pick = choice.selected;
    }
    for (interaction, button) in buttons.iter() {
        match interaction {
            Interaction::Pressed if button.0 < n => {
                pick = Some(button.0);
                // The click is the prompt's: drop the press so the release
                // that follows, after the prompt closes, is no map click.
                mouse.reset(MouseButton::Left);
            }
            Interaction::Hovered if button.0 < n => choice.selected = Some(button.0),
            _ => {}
        }
    }
    if pick.is_some() {
        state.choice_pick = pick;
    }
}

/// A click on the prompt uses what it names.
pub fn press_prompt(
    mut state: ResMut<ExploreState>,
    plate: Query<&Interaction, (With<PromptButton>, Changed<Interaction>)>,
) {
    if plate.iter().any(|i| *i == Interaction::Pressed)
        && let Some(focus) = &state.focus
    {
        state.interact_request = Some(focus.id.clone());
    }
}

/// The HUD beside the goal line, or under it where the window is narrow.
pub fn place_hud(
    window: Single<&Window>,
    scale: Option<Res<bevy::ui::UiScale>>,
    goal: Query<(&ComputedNode, &InheritedVisibility), With<crate::ui::goals::GoalPanel>>,
    fit: Option<Res<crate::ui::kit::Fit>>,
    mut hud: Query<(&mut Node, &ComputedNode), With<HudText>>,
) {
    // Fingers have the menu button in that corner.
    let corner = if fit.is_some_and(|f| f.fingers) { crate::ui::kit::FINGER + 12.0 } else { 8.0 };
    let width = window.width() / scale.map_or(1.0, |s| s.0);
    let size = |node: &ComputedNode| node.size() * node.inverse_scale_factor();
    let goal = goal.iter().find(|(_, seen)| seen.get()).map_or(Vec2::ZERO, |(node, _)| size(node));
    for (mut node, laid_out) in hud.iter_mut() {
        let room = (width - goal.x) / 2.0 - 22.0;
        let top = Val::Px(if size(laid_out).x > room { corner.max(goal.y + 18.0) } else { corner });
        if node.top != top {
            node.top = top;
        }
    }
}

/// The text of a card stands across it, or at its foot, in the dark strip there.
pub fn place_card_text(
    state: Res<ExploreState>,
    mut card: Query<&mut Node, With<CardNode>>,
    mut font: Query<&mut TextFont, With<CardText>>,
    mut hint: Query<(&mut Text, &mut TextColor), With<CardHint>>,
) {
    let low = state.card.as_ref().is_some_and(|c| c.low);
    let (side, edge, size) = match low {
        true => (AlignItems::FlexEnd, 30.0, 26.0),
        false => (AlignItems::Center, 60.0, 34.0),
    };
    for mut node in card.iter_mut() {
        if node.align_items != side {
            node.align_items = side;
            node.padding = UiRect::all(Val::Px(edge));
        }
    }
    for mut font in font.iter_mut() {
        if font.font_size != size {
            font.font_size = size;
        }
    }
    let Some(card) = &state.card else { return };
    let waited = ((card.total - card.left - 1.5) / 0.5).clamp(0.0, 1.0);
    for (mut text, mut color) in hint.iter_mut() {
        kit::put(&mut text, if kit::by_finger() { "Tap to go on" } else { "Click to go on" });
        color.0.set_alpha(0.75 * waited * card.alpha());
    }
}

fn style_color(style: PromptStyle) -> Color {
    match style {
        PromptStyle::Normal => Color::WHITE,
        PromptStyle::Muted => Color::srgb(0.86, 0.76, 0.56),
        PromptStyle::Urgent => Color::srgb(1.0, 0.88, 0.25),
        PromptStyle::Disabled => Color::srgb(0.55, 0.55, 0.55),
    }
}

/// Give the props whose picture changes (`looks`) the one of this moment.
pub fn dress_props(
    state: Res<ExploreState>,
    campaign: Res<CampaignState>,
    asset_server: Res<AssetServer>,
    mut props: Query<(&ExploreProp, &mut Sprite)>,
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };
    for (prop, mut sprite) in &mut props {
        if let Some(path) = runtime.prop_sprite(&prop.id, &*campaign)
            && sprite.image.path().is_none_or(|p| p.path() != std::path::Path::new(path))
        {
            sprite.image = asset_server.load(path.to_string());
        }
    }
}

/// Entity lookups for the explore UI (read-only, so they never conflict with
/// the component writers in [`update_explore_ui`]).
#[derive(SystemParam)]
pub struct ExploreUiMarks<'w, 's> {
    props: Query<'w, 's, (Entity, &'static ExploreProp)>,
    decor: Query<'w, 's, (Entity, &'static ExploreDecor)>,
    ring: Query<'w, 's, Entity, With<FocusRing>>,
    prompt_node: Query<'w, 's, Entity, With<PromptNode>>,
    prompt_text: Query<'w, 's, Entity, With<PromptText>>,
    busy_node: Query<'w, 's, Entity, With<BusyNode>>,
    busy_label: Query<'w, 's, Entity, With<BusyLabel>>,
    busy_fill: Query<'w, 's, Entity, With<BusyFill>>,
    hud: Query<'w, 's, Entity, With<HudText>>,
    tint: Query<'w, 's, Entity, With<TintOverlay>>,
    fade: Query<'w, 's, Entity, With<FadeOverlay>>,
    card_node: Query<'w, 's, Entity, With<CardNode>>,
    card_text: Query<'w, 's, Entity, With<CardText>>,
    card_image: Query<'w, 's, Entity, With<CardImage>>,
    choice_root: Query<'w, 's, Entity, With<ChoiceRoot>>,
    choice_prompt: Query<'w, 's, Entity, With<ChoicePromptText>>,
    choice_buttons: Query<'w, 's, (Entity, &'static ChoiceButton, &'static Children)>,
    choice_face: Query<'w, 's, Entity, With<ChoiceFace>>,
    say_nodes: Query<'w, 's, (Entity, &'static SayNode, &'static ComputedNode)>,
    say_texts: Query<'w, 's, (Entity, &'static SayText)>,
    say_faces: Query<'w, 's, (Entity, &'static SayFace)>,
}

/// Component writers for the explore UI.
#[derive(SystemParam)]
pub struct ExploreUiWriters<'w, 's> {
    vis: Query<'w, 's, &'static mut Visibility>,
    text: Query<'w, 's, &'static mut Text>,
    color: Query<'w, 's, &'static mut TextColor>,
    bg: Query<'w, 's, &'static mut BackgroundColor>,
    node: Query<'w, 's, &'static mut Node>,
    image: Query<'w, 's, &'static mut ImageNode>,
    transform: Query<'w, 's, &'static mut Transform, With<FocusRing>>,
}

impl ExploreUiWriters<'_, '_> {
    fn show(&mut self, e: Entity, on: bool) {
        if let Ok(mut v) = self.vis.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }
    fn text(&mut self, e: Entity, s: &str) {
        if let Ok(mut t) = self.text.get_mut(e)
            && t.0 != s
        {
            t.0 = s.to_string();
        }
    }
    fn image(&mut self, e: Entity, picture: Handle<Image>) {
        if let Ok(mut node) = self.image.get_mut(e)
            && node.image != picture
        {
            node.image = picture;
        }
    }
    fn color(&mut self, e: Entity, c: Color) {
        if let Ok(mut t) = self.color.get_mut(e) {
            t.0 = c;
        }
    }
    fn bg(&mut self, e: Entity, c: Color) {
        if let Ok(mut b) = self.bg.get_mut(e) {
            b.0 = c;
        }
    }
}

/// Push the explore state into every UI node and world marker.
pub fn update_explore_ui(
    state: Res<ExploreState>,
    campaign: Res<CampaignState>,
    window: Single<&Window>,
    scale: Option<Res<bevy::ui::UiScale>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    heroes: Query<&Position>,
    npcs: Query<&ExploreNpc>,
    map: Res<cc_sim::resources::MapResource>,
    m: ExploreUiMarks,
    mut w: ExploreUiWriters,
    mut fingers: Local<Option<bool>>,
    line: Option<Res<crate::ui::command_line::CommandLine>>,
    (mut faces, server): (ResMut<PortraitHandles>, Res<AssetServer>),
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };

    // What the pointer is on, or else what F would use.
    let named = state.pointed.as_ref().or(state.focus.as_ref());

    // Focus ring and prop visibility.
    for ring in m.ring.iter() {
        w.show(ring, named.is_some());
        if let Some(f) = named
            && let Ok(mut t) = w.transform.get_mut(ring)
        {
            let p = iso_on(&map.map, WorldPos::from_grid(f.pos));
            t.translation.x = p.x;
            t.translation.y = p.y;
        }
    }
    for (e, prop) in m.props.iter() {
        w.show(e, runtime.is_visible(&prop.id, &*campaign, None));
    }
    for (e, decor) in m.decor.iter() {
        w.show(e, runtime.decor_visible(decor.0, &*campaign));
    }

    // Prompt.
    let show_prompt = named.is_some() && state.busy.is_none();
    for e in m.prompt_node.iter() {
        w.show(e, show_prompt);
    }
    if let Some(f) = named {
        // The key only works on what is near.
        let near = state.focus.as_ref().is_some_and(|n| n.id == f.id);
        let text = if near && !*fingers.get_or_insert_with(crate::ui::kit::by_finger) {
            format!("[F]  {}", f.prompt)
        } else {
            f.prompt.clone()
        };
        for e in m.prompt_text.iter() {
            w.text(e, &text);
            w.color(e, style_color(f.style));
        }
    }

    // Busy bar.
    for e in m.busy_node.iter() {
        w.show(e, state.busy.is_some());
    }
    if let Some((label, total, left)) = &state.busy {
        for e in m.busy_label.iter() {
            w.text(e, &format!("{label}..."));
        }
        let pct = if *total > 0.0 { (1.0 - left / total).clamp(0.0, 1.0) } else { 1.0 };
        for e in m.busy_fill.iter() {
            if let Ok(mut node) = w.node.get_mut(e) {
                node.width = Val::Percent(pct * 100.0);
            }
        }
    }

    // HUD.
    let hud = runtime.hud_text(&*campaign);
    for e in m.hud.iter() {
        w.text(e, hud.as_deref().unwrap_or(""));
        w.bg(
            e,
            if hud.is_some() { Color::srgba(0.0, 0.0, 0.0, 0.55) } else { Color::NONE },
        );
    }

    // Clock tint, fade, card.
    let tint = match runtime.scene().clock.as_ref() {
        Some(c) if c.tint && state.is_scene => day_night_tint(runtime.hour),
        _ => (0.0, 0.0, 0.0, 0.0),
    };
    for e in m.tint.iter() {
        w.bg(e, Color::srgba(tint.0, tint.1, tint.2, tint.3));
    }
    for e in m.fade.iter() {
        w.bg(e, Color::srgba(0.0, 0.0, 0.0, state.fade_alpha));
    }
    let card_alpha = state.card.as_ref().map(|c| c.alpha()).unwrap_or(0.0);
    for e in m.card_node.iter() {
        w.show(e, state.card.is_some());
        w.bg(e, Color::srgba(0.0, 0.0, 0.0, card_alpha.max(state.fade_alpha)));
    }
    let picture = state.card.as_ref().and_then(|c| c.image.clone());
    for e in m.card_image.iter() {
        w.show(e, picture.is_some());
        if let (Some(handle), Ok(mut node)) = (&picture, w.image.get_mut(e)) {
            if node.image != *handle {
                node.image = handle.clone();
            }
            node.color = Color::srgba(1.0, 1.0, 1.0, card_alpha);
        }
    }
    if let Some(card) = &state.card {
        for e in m.card_text.iter() {
            w.text(e, &card.text);
            w.color(e, Color::srgba(1.0, 1.0, 1.0, card_alpha));
        }
    }

    // Choice.
    for e in m.choice_root.iter() {
        // It waits for whoever is in the middle of a sentence.
        w.show(e, state.choice.is_some() && !line.as_ref().is_some_and(|l| l.open));
    }
    if let Some(choice) = &state.choice {
        for e in m.choice_prompt.iter() {
            w.text(e, &choice.prompt);
        }
        for e in m.choice_face.iter() {
            if let Ok(mut node) = w.node.get_mut(e) {
                node.display = if choice.asks.is_some() { Display::Flex } else { Display::None };
            }
            if let Some(Asker { speaker, mood }) = &choice.asks {
                w.image(e, portraits::face(speaker, *mood, &mut faces, &server));
            }
        }
        for (e, button, children) in m.choice_buttons.iter() {
            let label = choice.options.get(button.0);
            if let Ok(mut node) = w.node.get_mut(e) {
                node.display = if label.is_some() { Display::Flex } else { Display::None };
            }
            if let Some(label) = label {
                w.bg(
                    e,
                    if Some(button.0) == choice.selected {
                        Color::srgba(0.32, 0.30, 0.16, 1.0)
                    } else {
                        Color::srgba(0.15, 0.15, 0.22, 1.0)
                    },
                );
                if let Some(child) = children.first() {
                    w.text(*child, &format!("{}.  {label}", button.0 + 1));
                }
            }
        }
    }

    // Speech lines over heads.
    let (cam, cam_t) = *camera;
    // UI is laid out in its own measure; the window's is `scale` times that.
    let scale = scale.map_or(1.0, |s| s.0);
    let (width, height) = (window.width() / scale, window.height() / scale);
    let mut taken: Vec<Rect> = Vec::new();
    for (e, slot, laid_out) in m.say_nodes.iter() {
        let i = slot.0;
        let size = laid_out.size() * laid_out.inverse_scale_factor();
        let placed = state.says.iter().filter(|b| b.shown()).nth(i).map(|b| {
            let anchor = match &b.who {
                None => state.hero.and_then(|h| heroes.get(h).ok()).map(|p| iso_on(&map.map, p.world)),
                Some(id) => npcs.iter().find(|n| &n.id == id).map(|n| n.screen_pos(&map.map)),
            };
            let text = match &b.who {
                None => format!("\"{}\"", b.text),
                Some(_) => format!("{}: \"{}\"", b.speaker, b.text),
            };
            let picture = portraits::face(&b.speaker, Mood::Calm, &mut faces, &server);
            let (x, y) = match anchor.and_then(|a| cam.world_to_viewport(cam_t, a.extend(0.0) + Vec3::Y * 64.0).ok()) {
                Some(vp) => {
                    let left = (vp.x / scale - SAY_WIDTH / 2.0).clamp(8.0, (width - SAY_WIDTH - 8.0).max(8.0));
                    // Its foot over the head, and over whatever somebody beside says.
                    let mut foot = vp.y / scale;
                    let over = |foot: f32| Rect::new(left, foot - size.y, left + SAY_WIDTH, foot);
                    while let Some(other) = taken.iter().find(|t| !t.intersect(over(foot)).is_empty()) {
                        foot = other.min.y - 4.0;
                    }
                    taken.push(over(foot));
                    (left, (foot - size.y).max(8.0))
                }
                // Off screen or no anchor: bottom centre.
                None => ((width - SAY_WIDTH) / 2.0, height - 230.0),
            };
            (x, y, text, picture)
        });
        w.show(e, placed.is_some());
        if let Some((x, y, text, picture)) = placed {
            if let Ok(mut node) = w.node.get_mut(e) {
                node.left = Val::Px(x);
                node.top = Val::Px(y);
            }
            for (words, _) in m.say_texts.iter().filter(|(_, of)| of.0 == i) {
                w.text(words, &text);
            }
            for (face, _) in m.say_faces.iter().filter(|(_, of)| of.0 == i) {
                w.image(face, picture.clone());
            }
        }
    }
}

/// A shut door falls shut once whoever was on the way through it is through.
pub fn door_leaves(
    state: Res<ExploreState>,
    campaign: Res<CampaignState>,
    npcs: Query<(&ExploreNpc, &InheritedVisibility)>,
    mut leaves: Query<(&DoorLeaf, &mut Visibility)>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };
    for (leaf, mut shown) in leaves.iter_mut() {
        let tiles = &runtime.scene().doors[leaf.0].tiles;
        let free = || !npcs.iter().any(|(n, seen)| seen.get() && n.goes_through(tiles));
        let shut = runtime.door_shut(leaf.0, &*campaign) && (*shown != Visibility::Hidden || free());
        if shown.set_if_neq(if shut { Visibility::Inherited } else { Visibility::Hidden }) && shut {
            sounds.write(PlaySound::new(Sound::Door));
        }
    }
}

/// Which HUD panels a mission hides.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum HudHiding {
    #[default]
    None,
    /// Other dream missions (the Strait): the RTS panels, once, on entering
    /// the mission. The AI AGENT panel and the minimap stay.
    Dream,
    /// Explore scenes, from the briefing on: everything, every frame.
    Explore,
}

impl HudHiding {
    fn hides(self, extra: bool) -> bool {
        match self {
            HudHiding::None => false,
            HudHiding::Dream => !extra,
            HudHiding::Explore => true,
        }
    }
}

/// Hide the RTS HUD, AI panel and minimap in explore scenes, and the RTS
/// HUD alone in other dream missions; restore them afterwards.
pub fn hide_rts_ui(
    campaign: Res<CampaignState>,
    scenes: Res<ExploreScenes>,
    mut prev: Local<HudHiding>,
    mut roots: Query<
        (&mut Visibility, Has<AgentChatRoot>, Has<MinimapNode>),
        Or<(
            With<ResourceBarRoot>,
            With<UnitPanelRoot>,
            With<AgentChatRoot>,
            With<MinimapNode>,
        )>,
    >,
) {
    let mode = hud_hiding(&campaign, &scenes);
    if mode != *prev {
        for (mut vis, agent, minimap) in roots.iter_mut() {
            let extra = agent || minimap;
            if mode.hides(extra) {
                *vis = Visibility::Hidden;
            } else if prev.hides(extra) {
                *vis = Visibility::Inherited;
            }
        }
        *prev = mode;
    } else if mode == HudHiding::Explore {
        // Enforce every frame: selection shows the command card again.
        for (mut vis, _, _) in roots.iter_mut() {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
}

pub fn hud_hiding(campaign: &CampaignState, scenes: &ExploreScenes) -> HudHiding {
    let dream = campaign
        .current_mission
        .as_ref()
        .is_some_and(|m| is_dream_mission(&m.mutators));
    match campaign.phase {
        CampaignPhase::Briefing | CampaignPhase::InMission if is_explore_mission(campaign, scenes) => {
            HudHiding::Explore
        }
        CampaignPhase::InMission if dream => HudHiding::Dream,
        _ => HudHiding::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn mission(file: &str) -> Arc<cc_core::mission::MissionDefinition> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign").join(file);
        Arc::new(ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
    }

    /// (resource bar, AI AGENT panel, minimap) visibility after each phase.
    fn run(file: &str, phases: &[CampaignPhase]) -> Vec<(Visibility, Visibility, Visibility)> {
        let mut app = App::new();
        app.insert_resource(ExploreScenes::default());
        app.add_systems(Startup, super::super::load_explore_scenes);
        app.insert_resource(CampaignState {
            current_mission: Some(mission(file)),
            ..default()
        });
        app.add_systems(Update, hide_rts_ui);
        let bar = app.world_mut().spawn((ResourceBarRoot, Visibility::Inherited)).id();
        let chat = app.world_mut().spawn((AgentChatRoot, Visibility::Inherited)).id();
        let map = app.world_mut().spawn((MinimapNode, Visibility::Inherited)).id();
        let mut out = Vec::new();
        for phase in phases {
            app.world_mut().resource_mut::<CampaignState>().phase = *phase;
            app.update();
            let vis = |e| *app.world().get::<Visibility>(e).unwrap();
            out.push((vis(bar), vis(chat), vis(map)));
        }
        out
    }

    /// Regression: the dialogue box sat under the fade overlay, so a line spoken over black
    /// (Le Chat opening "You Are a Cat") was an invisible box the player had to click through.
    #[test]
    fn dialogue_draws_over_the_fade_and_under_cards() {
        let mut app = App::new();
        app.add_systems(Startup, (|mut c: Commands| spawn_overlays(&mut c), crate::ui::dialogue::spawn_dialogue));
        app.update();
        let z = |app: &mut App, f: fn(&World, Entity) -> bool| -> i32 {
            let mut q = app.world_mut().query::<(Entity, &ZIndex)>();
            let w = app.world();
            q.iter(w).find(|(e, _)| f(w, *e)).map(|(_, z)| z.0).expect("node")
        };
        let fade = z(&mut app, |w, e| w.get::<FadeOverlay>(e).is_some());
        let card = z(&mut app, |w, e| w.get::<CardNode>(e).is_some());
        let choice = z(&mut app, |w, e| w.get::<ChoiceRoot>(e).is_some());
        let dialogue = z(&mut app, |w, e| w.get::<crate::ui::dialogue::DialogueStrip>(e).is_some());
        assert!(dialogue > fade, "dialogue {dialogue} under the fade {fade}");
        assert!(dialogue < card && dialogue < choice);
    }

    /// Regression (explore verifier): a mouse pick on a choice option in an
    /// RTS mission closed the prompt while the button was still down, and
    /// its release reached the map as a click-select that dropped the
    /// player's selection. The pick must take the whole click.
    #[test]
    fn a_mouse_pick_takes_the_whole_click() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Time<Real>>()
            .insert_resource(ExploreState {
                choice: Some(super::super::ChoicePrompt {
                    prompt: "Help Rex?".into(),
                    asks: None,
                    options: vec!["Help him.".into(), "Walk away.".into()],
                    selected: None,
                }),
                ..default()
            })
            .add_systems(Update, choice_input);
        app.world_mut().spawn((ChoiceButton(1), Interaction::Pressed));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<ExploreState>().choice_pick, Some(1));
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.release(MouseButton::Left);
        assert!(
            !mouse.just_released(MouseButton::Left),
            "the pick's release is a map click"
        );
    }

    /// Regression: a question came up as somebody pressed Enter to type an
    /// order, and that Enter picked the first answer unread. However late it
    /// comes, Enter answers only who has looked at an answer.
    #[test]
    fn an_enter_to_type_an_order_answers_nothing() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Time<Real>>()
            .insert_resource(ExploreState {
                choice: Some(super::super::ChoicePrompt {
                    prompt: "Whose voice?".into(),
                    asks: None,
                    options: vec!["Le Chat".into(), "Deepseek".into()],
                    selected: None,
                }),
                ..default()
            })
            .add_systems(Update, choice_input);
        let mut press = |key: KeyCode| {
            app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs(2));
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            app.world().resource::<ExploreState>().choice_pick
        };
        assert_eq!(press(KeyCode::Enter), None);
        assert_eq!(press(KeyCode::KeyS), None);
        assert_eq!(press(KeyCode::Enter), None, "a letter chooses nothing");
        assert_eq!(press(KeyCode::ArrowDown), None);
        assert_eq!(press(KeyCode::Enter), Some(0));
    }

    #[test]
    fn the_strait_keeps_its_minimap_and_ai_panel() {
        use Visibility::{Hidden as H, Inherited as I};
        let phases = [CampaignPhase::Briefing, CampaignPhase::InMission, CampaignPhase::Debriefing];
        // A dream mission with no scene: only the RTS panels go, and only in the mission.
        assert_eq!(run("dream_strait_prelude.ron", &phases), vec![(I, I, I), (H, I, I), (I, I, I)]);
        // An explore scene hides everything from the briefing on.
        assert_eq!(run("dream_office.ron", &phases), vec![(H, H, H), (H, H, H), (I, I, I)]);
    }
}
