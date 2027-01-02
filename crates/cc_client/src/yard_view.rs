//! What one sees of the yards of act 4: a voice that Kelpie lets through, what
//! blows up on purpose, what is lost, and whom one has to look after.

use bevy::prelude::*;

use cc_core::components::{BuildOrder, Building, BuildingKind, Dead, Owner, Position, UnitType, WaveMember};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::mission::{Voice, Yard};
use cc_sim::campaign::air::Air;
use cc_sim::campaign::polyglot::{Blast, Hears};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::yard::YardTurned;
use cc_sim::resources::MapResource;

use crate::LOCAL_PLAYER;
use crate::audio::{PlaySound, Sound};
use crate::input::InputMode;
use crate::renderer::camera::View;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::minimap::{ALARM, MinimapPings};
use crate::renderer::vfx::Particle;
use crate::ui::goals::GoalLine;
use crate::ui::under_attack::{Loss, Losses};

/// Over the units, under the fog's marks.
const Z: f32 = 101.4;

/// The colours the story gives them.
fn colour(voice: Voice) -> Color {
    match voice {
        Voice::LeChat => Color::srgb(1.0, 0.62, 0.18),
        Voice::Deepseek => Color::srgb(0.35, 0.72, 1.0),
        Voice::Gemineye => Color::srgb(0.78, 0.45, 1.0),
    }
}

/// Whoever hears a voice glows in its colour.
pub fn draw_voices(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    hearing: Query<(Entity, &Position, &Hears), Without<Dead>>,
    mut wait: Local<f32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.22 {
        return;
    }
    *wait = 0.0;
    for (unit, pos, hears) in hearing.iter() {
        let turn = time.elapsed_secs() * 3.0 + unit.index_u32() as f32 * 2.1;
        let at = on_ground(&map.map, pos.world) + Vec2::new(turn.cos() * 15.0, 4.0);
        commands.spawn((
            Particle::moving(0.7, Vec2::new(0.0, 46.0), 1.0, 0.4).fading(0.9, 0.0),
            Sprite {
                image: images.burst.clone(),
                color: colour(hears.voice),
                custom_size: Some(Vec2::splat(13.0)),
                ..default()
            },
            Transform::from_translation(at.extend(Z)),
        ));
    }
}

/// A yard goes up: a flash, fire that flies out over all of it, and smoke.
pub fn show_blasts(
    mut commands: Commands,
    mut blasts: MessageReader<Blast>,
    mut sounds: MessageWriter<PlaySound>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
) {
    for blast in blasts.read() {
        sounds.write(PlaySound::new(Sound::Explosion));
        sounds.write(PlaySound::new(Sound::Collapse));
        let middle = on_ground(&map.map, blast.at);
        let reach = blast.radius as f32 * 46.0;
        let mut puff = |particle: Particle, at: Vec2, size: Vec2, color: Color, star: bool, z: f32| {
            let image = if star { images.burst.clone() } else { images.puff.clone() };
            commands.spawn((
                particle,
                Sprite { image, color, custom_size: Some(size), ..default() },
                Transform::from_translation(at.extend(Z + z)),
            ));
        };
        puff(
            Particle::still(0.5, 0.5, 2.0).fading(0.95, 0.0),
            middle,
            Vec2::new(reach, reach * 0.6),
            Color::srgb(1.0, 0.93, 0.7),
            false,
            0.2,
        );
        for i in 0..44 {
            let turn = i as f32 * 2.4;
            let far = 0.3 + 0.7 * ((i * 7 % 11) as f32 / 11.0);
            let way = Vec2::from_angle(turn) * Vec2::new(1.0, 0.6) * reach * far;
            let (fire, late) = (i % 3 != 0, (i % 5) as f32 * 0.12);
            let color = match i % 4 {
                0 => Color::srgb(0.30, 0.27, 0.25),
                1 => Color::srgb(1.0, 0.78, 0.25),
                _ => Color::srgb(1.0, 0.45, 0.12),
            };
            let size = if fire { 34.0 } else { 74.0 };
            puff(
                Particle::moving(0.9 + late + if fire { 0.0 } else { 1.1 }, way + Vec2::Y * 34.0, 1.0, if fire { 0.3 } else { 1.9 })
                    .fading(if fire { 1.0 } else { 0.75 }, 0.0),
                middle + way * 0.25,
                Vec2::splat(size),
                color,
                fire,
                if fire { 0.1 } else { 0.0 },
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Yards, and who has to be looked after
// ---------------------------------------------------------------------------

const RED: Color = Color::srgb(1.0, 0.36, 0.28);
const GOLD: Color = Color::srgb(1.0, 0.82, 0.32);
const PLATE: Color = Color::srgba(0.02, 0.03, 0.06, 0.82);

/// A place the camera is to look at now.
#[derive(Resource, Default)]
pub struct LookAt(pub Option<WorldPos>);

/// The yards that are lost now.
pub fn lost_yards(campaign: Option<&CampaignState>) -> impl Iterator<Item = &Yard> {
    let up = campaign.filter(|c| c.phase == CampaignPhase::InMission);
    up.into_iter().flat_map(|c| {
        let yards = c.current_mission.iter().flat_map(|m| &m.yards);
        yards.filter(|y| c.flags.contains(&format!("lost.{}", y.id)))
    })
}

/// The ring or the words over a lost yard.
#[derive(Component)]
pub struct LostSign {
    yard: String,
    words: bool,
}

/// A lost yard says so on the spot until something stands there again.
pub fn draw_lost_yards(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    campaign: Res<CampaignState>,
    mut signs: Query<(Entity, &LostSign, &mut Transform)>,
) {
    let lost: Vec<&Yard> = lost_yards(Some(&campaign)).collect();
    let mut known = Vec::new();
    for (entity, sign, mut transform) in signs.iter_mut() {
        let Some(yard) = lost.iter().find(|y| y.id == sign.yard) else {
            commands.entity(entity).despawn();
            continue;
        };
        known.push(&yard.id);
        let beat = (time.elapsed_secs() * 2.6).sin();
        let at = on_ground(&map.map, WorldPos::from_grid(yard.at));
        if sign.words {
            transform.translation = (at + Vec2::Y * (96.0 + 2.0 * beat)).extend(Z);
        } else {
            transform.translation = at.extend(-0.5);
            transform.scale = Vec3::splat(1.0 + 0.05 * beat);
        }
    }
    for yard in lost.iter().filter(|y| !known.contains(&&y.id)) {
        commands.spawn((
            LostSign { yard: yard.id.clone(), words: false },
            Sprite {
                image: images.ring.clone(),
                color: RED,
                custom_size: Some(Vec2::new(250.0, 125.0)),
                ..default()
            },
            Transform::default(),
        ));
        commands.spawn((
            LostSign { yard: yard.id.clone(), words: true },
            Text2d::new(format!(" {} IS LOST \n build here to win it back ", yard.name.to_uppercase())),
            TextLayout::new_with_justify(Justify::Center),
            TextFont { font_size: 18.0, ..default() },
            TextColor(RED),
            TextBackgroundColor(PLATE),
            Transform::default(),
        ));
    }
}

/// A named place answers for what falls this near to it, in tiles.
const PLACE_REACH: i32 = 7;

/// "The North Heap", in the middle of a sentence.
fn within(name: &str) -> String {
    name.strip_prefix("The ").map_or(name.to_string(), |rest| format!("the {rest}"))
}

/// Houses of the player's that fell, yards that changed hands, and houses that
/// nobody builds any more are told over the small map.
#[allow(clippy::type_complexity)]
pub fn tell_of_losses(
    campaign: Res<CampaignState>,
    mut turned: MessageReader<YardTurned>,
    mut losses: ResMut<Losses>,
    mut sounds: MessageWriter<PlaySound>,
    mut pings: Option<ResMut<MinimapPings>>,
    fallen: Query<(&Building, &Position, &Owner), Added<Dead>>,
    plans: Query<(Entity, &BuildOrder, &Owner), Without<Dead>>,
    houses: Query<(&Building, &Position), Without<Dead>>,
    mut planned: Local<Vec<(Entity, BuildingKind, GridPos)>>,
) {
    if campaign.phase != CampaignPhase::InMission {
        // A skirmish (`Inactive`) has losses of its own to tell.
        if campaign.phase != CampaignPhase::Inactive {
            losses.0.clear();
        }
        planned.clear();
        turned.clear();
        return;
    }
    let yards = || campaign.current_mission.iter().flat_map(|m| &m.yards);
    let gone: Vec<&YardTurned> = turned.read().collect();
    let mut ruins: Vec<(&str, Option<String>, WorldPos)> = Vec::new();
    for yard in &gone {
        let told = if yard.lost { format!("{} is lost!", yard.name) } else { format!("{} is ours again", yard.name) };
        let at = WorldPos::from_grid(yard.at);
        losses.0.push(Loss { told, at, good: !yard.lost });
        sounds.write(PlaySound::new(if yard.lost { Sound::Warning } else { Sound::Objective }));
        if let Some(pings) = pings.as_mut().filter(|_| yard.lost) {
            pings.add(at, ALARM);
        }
    }
    for (house, pos, owner) in fallen.iter() {
        let at = pos.world.to_grid();
        let here = |y: &&Yard| (y.at.x - at.x).abs() <= y.radius && (y.at.y - at.y).abs() <= y.radius;
        let yard = yards().find(here);
        // That the whole yard is lost says it already.
        if owner.player_id != LOCAL_PLAYER || yard.is_some_and(|y| gone.iter().any(|g| g.lost && g.name == y.name)) {
            continue;
        }
        let named = campaign.current_mission.iter().flat_map(|m| &m.places);
        let far = |p: &GridPos| (p.x - at.x).abs().max((p.y - at.y).abs());
        let place = yard.map(|y| y.name.clone()).or_else(|| {
            named.filter(|p| far(&p.at) <= PLACE_REACH).min_by_key(|p| far(&p.at)).map(|p| p.name.clone())
        });
        ruins.push((house.kind.display_name(), place, pos.world));
    }
    // A yard that blows up is one thing and not five.
    while let Some((house, place, at)) = ruins.pop() {
        let others = ruins.len();
        ruins.retain(|(_, p, _)| *p != place || place.is_none());
        let what = match others - ruins.len() {
            0 => house.to_string(),
            n => format!("{} houses", n + 1),
        };
        let place = place.filter(|p| !p.to_lowercase().ends_with(&house.to_lowercase())).map_or(String::new(), |p| format!(" at {}", within(&p)));
        losses.0.push(Loss { told: format!("{what} destroyed{place}"), at, good: false });
    }
    let now: Vec<_> = plans
        .iter()
        .filter(|(_, _, o)| o.player_id == LOCAL_PLAYER)
        .map(|(e, plan, _)| (e, plan.building_kind, plan.position))
        .collect();
    for plan in planned.iter().filter(|plan| !now.contains(plan)) {
        let (_, kind, at) = plan;
        if !houses.iter().any(|(house, pos)| house.kind == *kind && pos.world.to_grid() == *at) {
            let told = format!("Nobody builds the {} now. Its price is back", kind.display_name());
            losses.0.push(Loss { told, at: WorldPos::from_grid(*at), good: false });
        }
    }
    *planned = now;
}

/// Somebody of `MissionDefinition::charges`, and the name over them.
#[derive(Component)]
pub struct LookedAfter(String);

#[derive(Component)]
pub struct ChargeSign {
    of: Entity,
    name: bool,
}

pub fn draw_charges(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    campaign: Res<CampaignState>,
    new: Query<(Entity, &WaveMember), (With<UnitType>, Without<LookedAfter>)>,
    charges: Query<(Entity, &Position, &LookedAfter), Without<Dead>>,
    mut signs: Query<(Entity, &ChargeSign, &mut Transform)>,
) {
    let wanted = || campaign.current_mission.iter().flat_map(|m| &m.charges);
    for (unit, member) in new.iter() {
        if let Some(charge) = wanted().find(|c| c.wave == member.wave_id) {
            commands.entity(unit).insert(LookedAfter(charge.name.clone()));
        }
    }
    let mut known = Vec::new();
    for (entity, sign, mut transform) in signs.iter_mut() {
        let Ok((unit, pos, _)) = charges.get(sign.of) else {
            commands.entity(entity).despawn();
            continue;
        };
        known.push(unit);
        let at = on_ground(&map.map, pos.world);
        if sign.name {
            transform.translation = (at + Vec2::Y * 84.0).extend(Z);
        } else {
            transform.translation = at.extend(-0.4);
            transform.scale = Vec3::splat(1.0 + 0.08 * (time.elapsed_secs() * 3.2).sin());
        }
    }
    for (unit, _, LookedAfter(name)) in charges.iter().filter(|(e, ..)| !known.contains(e)) {
        commands.spawn((
            ChargeSign { of: unit, name: false },
            Sprite {
                image: images.ring.clone(),
                color: GOLD,
                custom_size: Some(Vec2::new(92.0, 46.0)),
                ..default()
            },
            Transform::default(),
        ));
        commands.spawn((
            ChargeSign { of: unit, name: true },
            Text2d::new(format!(" {} ", name.to_uppercase())),
            TextFont { font_size: 16.0, ..default() },
            TextColor(GOLD),
            TextBackgroundColor(PLATE),
            Transform::default(),
        ));
    }
}

/// The view goes where the goal wants a house as soon as one is about to be
/// placed, so that "click the arrow" is a click on the spot. Not in a fight.
pub fn look_at_the_site(
    mode: Res<InputMode>,
    (goal, air): (Res<GoalLine>, Res<Air>),
    map: Res<MapResource>,
    mut look: ResMut<LookAt>,
    window: Single<&Window>,
    fit: Res<crate::ui::kit::Fit>,
    (mut camera, mut whose): (Single<(&mut Transform, &Projection), With<Camera2d>>, ResMut<View>),
    mut placing: Local<bool>,
) {
    let now = matches!(*mode, InputMode::BuildPlacement { .. });
    if now && !*placing && goal.site && goal.off_screen && !air.fighting() {
        look.0 = goal.mark;
    }
    *placing = now;
    if let Some(at) = look.0.take() {
        let (ref mut camera, projection) = *camera;
        let off = match projection {
            Projection::Orthographic(lens) => fit.free(&window).middle * lens.scale,
            _ => Vec2::ZERO,
        };
        camera.translation = (on_ground(&map.map, at) - off).extend(camera.translation.z);
        whose.hold();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: in a skirmish "The pond is empty" and "The army is gone" were
    /// wiped away in the same frame and nobody ever read them.
    #[test]
    fn a_skirmish_keeps_what_it_has_to_tell() {
        let mut app = App::new();
        app.init_resource::<CampaignState>()
            .init_resource::<Losses>()
            .add_message::<YardTurned>()
            .add_message::<PlaySound>()
            .add_systems(Update, tell_of_losses);
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::Inactive;
        let told = Loss { told: "The pond is empty".into(), at: WorldPos::from_grid(GridPos::new(3, 3)), good: false };
        app.world_mut().resource_mut::<Losses>().0.push(told);
        app.update();
        assert_eq!(app.world().resource::<Losses>().0.len(), 1);
    }
}
