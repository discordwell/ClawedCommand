//! What is on the air ([`cc_sim::campaign::air`]) where there is no bar for
//! orders: in the Strait. One row at the foot of the window, which no click
//! notices.

use bevy::prelude::*;

use cc_sim::campaign::air::Air;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_voice::VoiceScene;

use crate::dream_strait::keys_to_buttons;
use super::dialogue::PortraitHandles;
use super::stage::InScene;
use super::{kit, portraits, voices};

#[derive(Component)]
pub struct AirStrip;

#[derive(Component)]
pub struct AirFace;

#[derive(Component)]
pub struct AirName;

#[derive(Component)]
pub struct AirText;

const FACE: f32 = 36.0;

pub fn spawn_air_line(mut commands: Commands) {
    commands.spawn((AirStrip, kit::strip(43), Visibility::Hidden)).with_child((
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(10.0),
            padding: UiRect::new(Val::Px(6.0), Val::Px(14.0), Val::Px(5.0), Val::Px(5.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(kit::PANEL),
        children![
            (
                AirFace,
                ImageNode::default(),
                Node { width: Val::Px(FACE), height: Val::Px(FACE), flex_shrink: 0.0, ..default() },
            ),
            (
                AirName,
                kit::Letters(15.0, 13.0),
                kit::label("", 15.0, kit::INK),
                children![(
                    AirText,
                    TextSpan::new(""),
                    TextColor(kit::INK),
                    TextFont { font_size: 15.0, ..default() },
                )],
            ),
        ],
    ));
}

pub fn draw_air_line(
    air: Res<Air>,
    campaign: Res<CampaignState>,
    (bar, scene, fit): (Res<VoiceScene>, Res<InScene>, Res<kit::Fit>),
    server: Res<AssetServer>,
    mut faces: ResMut<PortraitHandles>,
    strip: Single<(&mut Visibility, &mut Node), (With<AirStrip>, Without<AirFace>)>,
    face: Single<(&mut ImageNode, &mut Node), With<AirFace>>,
    name: Single<(&mut Text, &mut TextColor), With<AirName>>,
    mut text: Single<&mut TextSpan, With<AirText>>,
) {
    let (mut vis, mut place) = strip.into_inner();
    let playing = campaign.phase == CampaignPhase::InMission && !scene.0;
    let line = air.line().filter(|_| playing && *bar != VoiceScene::Rts);
    kit::show(&mut vis, line.is_some());
    let Some(line) = line else { return };
    // On a phone the buttons of the Strait have the foot of the window.
    let (top, bottom) = match *fit {
        f if f.low => (Val::Px(82.0), Val::Auto),
        f if f.small() => (Val::Px(118.0), Val::Auto),
        _ => (Val::Auto, Val::Px(14.0)),
    };
    if (place.top, place.bottom) != (top, bottom) {
        (place.top, place.bottom) = (top, bottom);
    }
    let (mut name, mut color) = name.into_inner();
    kit::put(&mut name, &format!("{}  ", line.speaker));
    color.set_if_neq(TextColor(voices::color_of(&line.speaker)));
    let said = if kit::by_finger() { keys_to_buttons(&line.text) } else { line.text.clone() };
    if text.0 != said {
        text.0 = said;
    }
    let (mut image, mut node) = face.into_inner();
    let key = portraits::key_of(line);
    let display = if key.is_some() { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if let Some(key) = key {
        let picture = portraits::portrait_image(&key, &mut faces, &server);
        if image.image != picture {
            image.image = picture;
        }
    }
}
