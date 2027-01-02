//! Title screen: the game's front door. Shown while the campaign phase is
//! `MainMenu`; nothing simulates behind it.

use bevy::prelude::*;

use cc_core::mission::MissionDefinition;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::campaign_save;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};

/// Resource: campaign missions loaded from RON files (demos excluded).
#[derive(Resource, Default)]
pub struct AvailableMissions {
    pub missions: Vec<MissionDefinition>,
}

/// Marker for the title screen root.
#[derive(Component)]
pub struct TitleScreenRoot;

/// The otter beside the buttons, and over them on a phone held upright.
#[derive(Component)]
pub struct TitleHero;

#[derive(Component)]
pub struct TitleHeadline;

/// The same rule as `fit` in site/play/title.js.
pub fn fold_title(
    fit: Res<super::kit::Fit>,
    window: Single<&Window>,
    buttons: Query<(), With<TitleButton>>,
    mut root: Query<&mut Node, (With<TitleScreenRoot>, Without<TitleHero>)>,
    mut hero: Query<&mut Node, With<TitleHero>>,
    mut headline: Query<&mut TextFont, With<TitleHeadline>>,
) {
    let upright = fit.narrow && !fit.low;
    if fit.is_changed() {
        for mut node in &mut root {
            node.flex_direction = if upright { FlexDirection::ColumnReverse } else { FlexDirection::Row };
            node.justify_content = if upright { JustifyContent::FlexEnd } else { JustifyContent::SpaceBetween };
            node.row_gap = Val::Px(18.0);
        }
    }
    // Upright she gets what the words, the buttons and the sound switches leave, and
    // stays away where that is next to nothing.
    let high = window.height() / super::kit::scale_for(window.width(), window.height());
    let left = high - 436.0 - 60.0 * buttons.iter().count() as f32;
    let side = Val::Px(match upright {
        true if left < 90.0 => 0.0,
        true => left.min(360.0),
        false => 420.0,
    });
    for mut node in &mut hero {
        if node.width != side {
            (node.width, node.height) = (side, side);
        }
    }
    // Where there is no height to spare the headline takes one line and not two.
    let size = if fit.low || upright && left < 90.0 { 40.0 } else { 56.0 };
    for mut font in &mut headline {
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

/// A title screen button. The page has the same ones (site/play/index.html), and
/// names one by its place in here.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleButton {
    Continue,
    NewCampaign,
    Skirmish,
    /// The page's dialog with the line to copy (site/play/claude.js).
    Claude,
    /// Battles that Claude played.
    Watch,
    Quit,
}

impl TitleButton {
    fn is_there(self) -> bool {
        let page = cfg!(target_arch = "wasm32");
        match self {
            Self::Continue | Self::NewCampaign | Self::Skirmish => true,
            Self::Claude | Self::Watch => page,
            // A browser tab has nothing to quit to.
            Self::Quit => !page,
        }
    }
}

const BUTTON_IDLE: Color = Color::srgba(0.12, 0.16, 0.22, 0.92);
const BUTTON_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.96);
const ACCENT: Color = Color::srgb(0.45, 0.85, 0.78);

pub fn spawn_campaign_menu(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            TitleScreenRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::axes(Val::Percent(8.0), Val::Percent(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.035, 0.05, 0.08)),
            Visibility::Hidden,
            ZIndex(150),
        ))
        .with_children(|root| {
            // Left: title and buttons
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|col| {
                col.spawn((
                    TitleHeadline,
                    Text::new("CLAWED COMMAND"),
                    TextColor(Color::srgb(0.93, 0.95, 0.97)),
                    TextFont {
                        font_size: 56.0,
                        ..default()
                    },
                ));
                col.spawn((
                    Text::new("Yell at your army. It might listen."),
                    TextColor(ACCENT),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    Node {
                        margin: UiRect::bottom(Val::Px(28.0)),
                        ..default()
                    },
                ));
                for (button, label) in [
                    (TitleButton::Continue, "CONTINUE"),
                    (TitleButton::NewCampaign, "NEW CAMPAIGN"),
                    (TitleButton::Skirmish, "SKIRMISH"),
                    (TitleButton::Claude, "LET YOUR CLAUDE COMMAND"),
                    (TitleButton::Watch, "WATCH CLAUDE PLAY"),
                    (TitleButton::Quit, "QUIT"),
                ] {
                    if !button.is_there() {
                        continue;
                    }
                    col.spawn((
                        button,
                        Button,
                        Node {
                            width: Val::Px(300.0),
                            padding: UiRect::axes(Val::Px(20.0), Val::Px(12.0)),
                            border: UiRect::left(Val::Px(3.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(BUTTON_IDLE),
                        BorderColor::all(ACCENT),
                    ))
                    .with_child((
                        Text::new(label),
                        TextColor(Color::srgb(0.92, 0.94, 0.96)),
                        TextFont {
                            font_size: 18.0,
                            ..default()
                        },
                    ));
                }
            });

            // Right: the hero, large and quiet. On the web the page draws her, from
            // before there is a game (site/play/title.js), and this keeps her place.
            let place = Node { width: Val::Px(420.0), height: Val::Px(420.0), ..default() };
            let mut hero = root.spawn((TitleHero, place));
            if cfg!(not(target_arch = "wasm32")) {
                hero.insert(ImageNode {
                    image: asset_server.load("title/kelpie.png"),
                    color: Color::srgba(1.0, 1.0, 1.0, 0.55),
                    ..default()
                });
            }
        });
}

/// Show the title screen in `MainMenu`, hide CONTINUE without a save, and act
/// on the buttons.
pub fn update_campaign_menu(
    mut campaign: ResMut<CampaignState>,
    mut requests: ResMut<PendingMissionRequest>,
    mut skirmish: ResMut<crate::skirmish::SkirmishMenuOpen>,
    mut watch: ResMut<crate::watch::Watch>,
    mut exit: MessageWriter<AppExit>,
    mut has_save: Local<Option<bool>>,
    mut root_vis: Query<&mut Visibility, (With<TitleScreenRoot>, Without<TitleButton>)>,
    mut buttons: Query<
        (&TitleButton, Ref<Interaction>, &mut BackgroundColor, &mut Visibility),
        Without<TitleScreenRoot>,
    >,
) {
    let show = campaign.phase == CampaignPhase::MainMenu;
    for mut vis in root_vis.iter_mut() {
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if !show {
        *has_save = None;
        return;
    }
    // Look for a save once each time the title screen opens, not every frame.
    let has_save = *has_save.get_or_insert_with(campaign_save::save_exists);

    let mut pressed = None;
    for (button, interaction, mut bg, mut vis) in buttons.iter_mut() {
        if *button == TitleButton::Continue {
            *vis = if has_save {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        bg.0 = if *interaction == Interaction::None {
            BUTTON_IDLE
        } else {
            BUTTON_HOVER
        };
        if *interaction == Interaction::Pressed && interaction.is_changed() {
            pressed = Some(*button);
        }
    }

    #[cfg(target_arch = "wasm32")]
    if let Some(early) = crate::web::pressed() {
        pressed = [TitleButton::Continue, TitleButton::NewCampaign, TitleButton::Skirmish, TitleButton::Watch]
            .get(early as usize)
            .copied();
    }

    match pressed {
        Some(TitleButton::NewCampaign) => {
            // Straight into the first mission: the map comes when there is
            // something to choose on it.
            campaign.start_new_campaign(CampaignPhase::MainMenu);
            requests.set(MissionRequest::start_id("prologue"));
        }
        Some(TitleButton::Continue) => match campaign_save::load_campaign() {
            Ok(data) => {
                campaign.completed_missions = data.completed_missions;
                campaign.persistent = data.persistent;
                match data.current_mission_id {
                    Some(id) => requests.set(MissionRequest::start_id(id)),
                    None => campaign.phase = CampaignPhase::WorldMap,
                }
            }
            Err(e) => warn!("Failed to load campaign save: {e}"),
        },
        Some(TitleButton::Skirmish) => skirmish.0 = true,
        Some(TitleButton::Claude) => {
            #[cfg(all(target_arch = "wasm32", feature = "wasm-agent"))]
            crate::commander::tab::open_dialog();
        }
        Some(TitleButton::Watch) => watch.list = true,
        Some(TitleButton::Quit) => {
            exit.write(AppExit::Success);
        }
        None => {}
    }
}
