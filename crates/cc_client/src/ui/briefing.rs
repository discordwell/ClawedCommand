//! The briefing: one screen, a few sentences and the goals. A click anywhere
//! shows all of the text; the next one begins.

use bevy::prelude::*;

use cc_core::mission::{MissionDefinition, ObjectiveCondition};
use cc_core::mutator::MissionMutator;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::cinematic::{act_display_name, faction_accent_color, faction_hero_portrait};
use super::dialogue::PortraitHandles;
use super::kit;

const LETTERS_A_SECOND: f32 = 90.0;

/// Briefing typewriter state.
#[derive(Resource, Default)]
pub struct BriefingTypewriter {
    /// Seconds the briefing has been up.
    shown_for: f32,
    /// All of the text is asked for.
    complete: bool,
    full_text: String,
}

impl BriefingTypewriter {
    /// How many letters have appeared.
    pub fn letters(&self) -> usize {
        let all = self.full_text.chars().count();
        if self.complete { all } else { all.min((self.shown_for * LETTERS_A_SECOND) as usize) }
    }

    /// Show all of the text, as after a click.
    #[cfg(test)]
    pub fn read(&mut self) {
        self.shown_for = 1.0;
        self.complete = true;
    }

    fn all_there(&self) -> bool {
        self.letters() == self.full_text.chars().count()
    }
}

/// Marker for the briefing overlay root.
#[derive(Component)]
pub struct BriefingRoot;

#[derive(Component)]
pub struct BriefingCard;

/// The texts of the card, in the order they stand.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum BriefingLine {
    Act,
    Name,
    Text,
    Goals,
}

/// The part of the text that has not appeared yet: it keeps its place, so the
/// card does not grow while one reads.
#[derive(Component)]
pub struct BriefingRest;

/// Marker for the BEGIN MISSION button.
#[derive(Component)]
pub struct BriefingStartButton;

/// Marker for the portrait image.
#[derive(Component)]
pub struct BriefingPortrait;

pub fn spawn_briefing(mut commands: Commands) {
    commands
        .spawn((BriefingRoot, kit::screen(Color::srgba(0.0, 0.0, 0.0, 0.45), 105)))
        .with_child((
            BriefingCard,
            kit::card(660.0),
            Children::spawn((
                Spawn((
                    Node { column_gap: Val::Px(14.0), align_items: AlignItems::Center, ..default() },
                    children![
                        (
                            BriefingPortrait,
                            ImageNode::default(),
                            Node {
                                width: Val::Px(84.0),
                                height: Val::Px(84.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ),
                        (
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(4.0),
                                flex_shrink: 1.0,
                                ..default()
                            },
                            children![
                                (BriefingLine::Act, kit::label("", 13.0, kit::ACCENT)),
                                (BriefingLine::Name, kit::label("", 26.0, kit::INK)),
                            ],
                        ),
                    ],
                )),
                Spawn((
                    BriefingLine::Text,
                    kit::label("", 17.0, kit::INK),
                    children![(
                        BriefingRest,
                        TextSpan::new(""),
                        TextColor(Color::NONE),
                        TextFont { font_size: 17.0, ..default() },
                    )],
                )),
                Spawn((BriefingLine::Goals, kit::label("", 15.0, kit::GOLD))),
                Spawn((
                    Node { align_self: AlignSelf::Center, ..default() },
                    children![kit::button(BriefingStartButton, "BEGIN MISSION", kit::MAIN)],
                )),
            )),
        ));
}

/// The goals as the briefing lists them. What only fails a mission is no goal.
fn goals(mission: &MissionDefinition) -> String {
    let lines = mission
        .objectives
        .iter()
        .filter(|o| !matches!(o.condition, ObjectiveCondition::HeroDied(_)))
        .map(|o| {
            let bonus = if o.primary { "" } else { " (bonus)" };
            format!("\u{2022} {}{bonus}", o.description)
        });
    lines.collect::<Vec<_>>().join("\n")
}

pub fn update_briefing(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    mut typewriter: ResMut<BriefingTypewriter>,
    mut root: Query<&mut Visibility, With<BriefingRoot>>,
    mut card: Query<&mut BorderColor, With<BriefingCard>>,
    mut lines: Query<(&BriefingLine, &mut Text, &mut TextColor)>,
    mut rest: Query<&mut TextSpan, With<BriefingRest>>,
    mut portrait: Query<&mut ImageNode, With<BriefingPortrait>>,
    asset_server: Res<AssetServer>,
    mut portraits: ResMut<PortraitHandles>,
    scenes: Option<Res<crate::explore::ExploreScenes>>,
) {
    let mission =
        campaign.current_mission.as_ref().filter(|_| campaign.phase == CampaignPhase::Briefing);
    for mut vis in root.iter_mut() {
        kit::show(&mut vis, mission.is_some());
    }
    let Some(mission) = mission else {
        if typewriter.shown_for > 0.0 {
            *typewriter = BriefingTypewriter::default();
        }
        return;
    };
    if typewriter.shown_for == 0.0 {
        typewriter.full_text = mission.briefing_for(&*campaign).to_string();
    }
    typewriter.shown_for += time.delta_secs().max(0.001);

    let accent = faction_accent_color(mission.act);
    for mut border in card.iter_mut() {
        border.set_all(accent);
    }
    let cut = typewriter.letters();
    let shown: String = typewriter.full_text.chars().take(cut).collect();
    for (line, mut text, mut color) in lines.iter_mut() {
        match line {
            BriefingLine::Act => {
                kit::put(&mut text, act_display_name(mission.act));
                color.0 = accent;
            }
            BriefingLine::Name => kit::put(&mut text, &mission.name),
            BriefingLine::Text => kit::put(&mut text, &shown),
            BriefingLine::Goals => kit::put(&mut text, &goals(mission)),
        }
    }
    if let Ok(mut rest) = rest.single_mut() {
        let hidden: String = typewriter.full_text.chars().skip(cut).collect();
        if rest.0 != hidden {
            rest.0 = hidden;
        }
    }
    if let Ok(mut img) = portrait.single_mut() {
        // Explore scenes name their own portrait (Kell, not the act's hero).
        let scene_portrait = scenes
            .as_ref()
            .and_then(|sc| sc.get(&mission.id))
            .and_then(|sc| sc.portrait.clone());
        let act = mission.act;
        img.image = briefing_portrait(scene_portrait.as_deref(), act, &mut portraits, &asset_server);
    }
}

/// The briefing card's portrait: the scene's dialogue portrait key, resolved the way the
/// dialogue box resolves it (portraits.ron, or an initial tile for a character with no art
/// yet), else the act's hero art.
fn briefing_portrait(
    scene_key: Option<&str>,
    act: u32,
    portraits: &mut PortraitHandles,
    server: &AssetServer,
) -> Handle<Image> {
    match scene_key {
        Some(key) => crate::ui::portraits::portrait_image(key, portraits, server),
        None => {
            let file = faction_hero_portrait(act);
            portraits
                .handles
                .entry(file.to_string())
                .or_insert_with(|| server.load(format!("portraits/{file}.png")))
                .clone()
        }
    }
}

/// A mission without a briefing starts at once: its text is empty, or it is a
/// dream that skips it.
pub fn skips_briefing(mission: &MissionDefinition, campaign: &CampaignState) -> bool {
    mission.briefing_for(campaign).is_empty()
        || mission
            .mutators
            .iter()
            .any(|m| matches!(m, MissionMutator::DreamSequence { skip_briefing: true, .. }))
}

/// Click, Enter or Space: first all of the text, then the mission. The button
/// begins at once.
pub fn briefing_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut campaign: ResMut<CampaignState>,
    mut typewriter: ResMut<BriefingTypewriter>,
    start: Query<&Interaction, (With<BriefingStartButton>, Changed<Interaction>)>,
) {
    if campaign.phase != CampaignPhase::Briefing {
        return;
    }
    if campaign.current_mission.as_ref().is_some_and(|m| skips_briefing(m, &campaign)) {
        campaign.phase = CampaignPhase::InMission;
        return;
    }
    // The click that opened the briefing is not one for it.
    if typewriter.shown_for < 0.15 {
        return;
    }
    let start = start.iter().any(|i| *i == Interaction::Pressed);
    let go_on = mouse.just_pressed(MouseButton::Left)
        || keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]);
    if start || go_on && typewriter.all_there() {
        campaign.phase = CampaignPhase::InMission;
        // The click is used up here: the map must not take it for an order.
        mouse.reset(MouseButton::Left);
    } else if go_on {
        typewriter.complete = true;
    }
}

#[cfg(test)]
mod portrait_tests {
    use super::*;

    /// Regression: the click that began a story scene was also one on the floor
    /// under the button, and the hero walked off by himself.
    #[test]
    fn the_click_that_begins_the_mission_is_no_order() {
        let mut app = App::new();
        let mut campaign = CampaignState::default();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign/dream_office.ron");
        campaign.load_mission(ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap());
        campaign.phase = CampaignPhase::Briefing;
        let mut read = BriefingTypewriter::default();
        read.read();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(campaign)
            .insert_resource(read)
            .add_systems(Update, briefing_input_system);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<CampaignState>().phase, CampaignPhase::InMission);
        let mouse = app.world().resource::<ButtonInput<MouseButton>>();
        assert!(!mouse.just_pressed(MouseButton::Left) && !mouse.pressed(MouseButton::Left));
    }

    /// Regression: the briefing card loaded `portraits/<key>.png` for a scene's portrait key,
    /// so a character whose key is not a file (Lorraine; any key mapped in portraits.ron)
    /// showed an empty frame.
    #[test]
    fn a_scene_portrait_key_without_a_file_still_shows_a_picture() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut handles = PortraitHandles::default();
        let mut shown = Vec::new();
        for key in ["portrait_lorraine", "portrait_kelpie", "portrait_kell_fisher"] {
            shown.push((key, briefing_portrait(Some(key), 4, &mut handles, &server)));
        }
        shown.push(("act art", briefing_portrait(None, 4, &mut handles, &server)));
        app.update(); // added images land in Assets<Image>
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for (what, h) in shown {
            let ok = match h.path() {
                Some(path) => dir.join(path.path()).exists(),
                None => app.world().resource::<Assets<Image>>().get(&h).is_some(),
            };
            assert!(ok, "{what} -> {:?}", h.path());
        }
    }
}
