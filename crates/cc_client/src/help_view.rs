//! Helpers that come in the middle of a mission: a line to tap and rings on the
//! small map say where, and a ring and their number stand over them.

use bevy::prelude::*;

use cc_core::components::{Backdrop, Dead, HeroIdentity, Look, Owner, Position, UnitType, WaveMember};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{MapResource, SimClock};

use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::minimap::{HELP, MinimapPings};
use crate::ui::kit;
use crate::ui::stage::InScene;
use crate::ui::under_attack::{Loss, Losses};
use crate::ui::unit_panel::plural;
use crate::who::Who;

/// Over the fog, under every screen.
const Z: f32 = 101.6;
/// So long it stands over them, and the last of it while it fades.
const STAYS_SECS: f32 = 8.0;
const FADES_SECS: f32 = 1.0;
/// Who is there this early has been there from the beginning.
const BEGINNING_TICKS: u64 = 10;

/// What stands over `who`, or the ring under it.
#[derive(Component)]
pub struct HelpSign {
    who: Entity,
    left: f32,
    over: f32,
}

/// "2 Hissers", or "Felix Nine", or "7 more" of several kinds.
fn told(names: &[&str], hero: bool) -> String {
    match names {
        [name] if hero => name.to_string(),
        [name] => format!("1 {name}"),
        [first, rest @ ..] if rest.iter().all(|n| n == first) => format!("{} {}", names.len(), plural(first)),
        _ => format!("{} more", names.len()),
    }
}

#[allow(clippy::type_complexity)]
pub fn greet_helpers(
    mut commands: Commands,
    (clock, campaign, explore): (Res<SimClock>, Res<CampaignState>, Res<ExploreState>),
    images: Res<MarkImages>,
    mut losses: ResMut<Losses>,
    mut pings: Option<ResMut<MinimapPings>>,
    new: Query<
        (Entity, &Position, &Owner, &UnitType, Option<&HeroIdentity>, Option<&Look>),
        (Added<WaveMember>, Without<Backdrop>),
    >,
) {
    if campaign.phase != CampaignPhase::InMission || explore.is_scene || clock.tick < BEGINNING_TICKS {
        return;
    }
    let helpers: Vec<_> = new.iter().filter(|(_, _, owner, ..)| owner.player_id == LOCAL_PLAYER).collect();
    let Some((first, at)) = helpers.first().map(|h| (h.0, h.1.world)) else {
        return;
    };
    let names: Vec<&str> = helpers.iter().map(|(_, _, _, unit, hero, look)| Who::new(unit.kind, *hero, *look).name()).collect();
    let who = told(&names, helpers[0].4.is_some());
    let verb = if names.len() == 1 { "is" } else { "are" };
    losses.0.push(Loss { told: format!("{who} {verb} here to help"), at, good: true });
    if let Some(pings) = pings.as_mut() {
        pings.add(at, HELP);
    }
    for (unit, ..) in &helpers {
        commands.spawn((
            HelpSign { who: *unit, left: STAYS_SECS, over: 0.0 },
            Sprite {
                image: images.select.clone(),
                color: kit::ACCENT,
                custom_size: Some(Vec2::new(96.0, 48.0)),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, -0.4),
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        HelpSign { who: first, left: STAYS_SECS, over: 84.0 },
        Text2d::new(format!("+{who}")),
        TextFont { font_size: 21.0, ..default() },
        TextColor(kit::ACCENT),
        bevy::sprite::Text2dShadow { offset: Vec2::new(1.5, -1.5), color: Color::BLACK },
        Transform::from_xyz(0.0, 0.0, Z),
        Visibility::Hidden,
    ));
}

pub fn draw_helpers(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    (eye, scene): (Single<&Projection, With<Camera2d>>, Res<InScene>),
    who: Query<&Position, Without<Dead>>,
    mut signs: Query<(
        Entity,
        &mut HelpSign,
        &mut Transform,
        &mut Visibility,
        Option<&mut Sprite>,
        Option<&mut TextColor>,
    )>,
) {
    // As large on the glass however far away.
    let zoom = match *eye {
        Projection::Orthographic(lens) => lens.scale.max(0.8),
        _ => 1.0,
    };
    for (entity, mut sign, mut at, mut seen, ring, words) in &mut signs {
        sign.left -= time.delta_secs();
        let Some(pos) = who.get(sign.who).ok().filter(|_| sign.left > 0.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let alpha = (sign.left / FADES_SECS).min(1.0);
        let feet = on_ground(&map.map, pos.world) + Vec2::Y * sign.over;
        at.translation = feet.extend(at.translation.z);
        kit::show(&mut seen, !scene.0);
        if let Some(mut ring) = ring {
            ring.color.set_alpha(alpha);
            at.scale = Vec3::splat(1.0 + 0.12 * (time.elapsed_secs() * 4.0).sin());
        }
        if let Some(mut words) = words {
            words.0.set_alpha(alpha);
            at.scale = Vec3::splat(zoom);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_has_come_is_said_as_one_says_it() {
        assert_eq!(told(&["Hisser", "Hisser"], false), "2 Hissers");
        assert_eq!(told(&["Chonk"], false), "1 Chonk");
        assert_eq!(told(&["Patches"], true), "Patches");
        assert_eq!(told(&["Chonk", "Hisser", "Hisser"], false), "3 more");
    }
}
