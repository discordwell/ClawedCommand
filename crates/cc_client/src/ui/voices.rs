//! Voices that all talk at once (`TriggerAction::Burst`). Their lines lie over
//! each other across the window, like a radio gone mad, each in the colour and
//! with the sound of its speaker, and after a few seconds they are gone.

use bevy::prelude::*;

use cc_core::mission::DialogueLine;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::kit;
use crate::audio::{PlaySound, Sound, Talker, Vowel};

/// How long a voice is heard, and how long after the one before it sets in: one
/// catches each of them, and loses it again in the noise.
const SECS: f32 = 6.0;
const STAGGER: f32 = 0.4;
const LETTERS_A_SECOND: f32 = 34.0;
const SYLLABLE: f32 = 0.13;

/// Where the voices stand (percent of the window), how large and how tilted.
const PLACES: [(f32, f32, f32, f32); 6] = [
    (8.0, 24.0, 25.0, -0.05),
    (46.0, 33.0, 16.0, 0.03),
    (18.0, 45.0, 26.0, 0.07),
    (50.0, 52.0, 21.0, -0.04),
    (10.0, 58.0, 18.0, 0.02),
    (38.0, 69.0, 21.0, -0.06),
];

#[derive(Component)]
pub struct Voice {
    line: String,
    talker: Talker,
    rate: f32,
    color: Color,
    /// Seconds since it set in; below zero it has not yet.
    age: f32,
    next_syllable: f32,
}

/// The colour of a name, wherever it stands: that of the face beside it, for those who glow.
pub fn color_of(speaker: &str) -> Color {
    match speaker {
        "Le Chat" | "Vet" => Color::srgb(0.45, 0.78, 1.0),
        "Internal-chat-7" => Color::srgb(0.63, 0.78, 0.9),
        "Claudeus Maximus" => Color::srgb(0.45, 0.95, 0.5),
        "Gemineye" => Color::srgb(0.75, 0.55, 1.0),
        "Llhama" => Color::srgb(1.0, 0.62, 0.25),
        "Grok" => Color::srgb(1.0, 0.45, 0.66),
        "Deepseek" => Color::srgb(1.0, 0.92, 0.76),
        _ => kit::GOLD,
    }
}

/// Set them off. How long they last, in seconds.
pub fn spawn(commands: &mut Commands, lines: &[DialogueLine]) -> f32 {
    for (i, line) in lines.iter().enumerate() {
        let (left, top, size, tilt) = PLACES[i % PLACES.len()];
        let (talker, rate) = Talker::of(&line.speaker);
        commands.spawn((
            Voice {
                // Of many at once one hears the noise.
                line: line.text.clone(),
                talker,
                rate,
                color: color_of(&line.speaker),
                age: -(i as f32) * STAGGER,
                next_syllable: 0.0,
            },
            kit::label("", size, Color::NONE),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(left),
                top: Val::Percent(top),
                max_width: Val::Percent(46.0),
                ..default()
            },
            UiTransform::from_rotation(Rot2::radians(tilt)),
            ZIndex(42),
        ));
    }
    SECS + lines.len() as f32 * STAGGER
}

pub fn babble(
    mut commands: Commands,
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut sounds: MessageWriter<PlaySound>,
    mut voices: Query<(Entity, &mut Voice, &mut Text, &mut TextColor, &mut UiTransform)>,
) {
    for (entity, mut voice, mut text, mut color, mut place) in voices.iter_mut() {
        voice.age += time.delta_secs();
        if voice.age > SECS || campaign.phase != CampaignPhase::InMission {
            commands.entity(entity).despawn();
            continue;
        }
        let age = voice.age.max(0.0);
        let letters = (age * LETTERS_A_SECOND) as usize;
        kit::put(&mut text, &voice.line.chars().take(letters).collect::<String>());
        // Bad reception: it flickers and shakes, and at the end it fades.
        let wave = (age * 23.0 + entity.index_u32() as f32).sin();
        let fade = ((SECS - age) / 0.5).min(1.0);
        color.0 = voice.color.with_alpha(fade * (0.82 + 0.18 * wave));
        place.translation = Val2::px(wave * 1.5, (age * 31.0).cos());
        if age >= voice.next_syllable && age < SECS - 0.4 {
            voice.next_syllable = age + SYLLABLE;
            let vowel = voice.line.chars().skip(letters).find_map(Vowel::of);
            if let Some(vowel) = vowel {
                sounds.write(PlaySound::new(Sound::Talk(voice.talker, vowel)).rate(voice.rate));
            }
        }
    }
}
