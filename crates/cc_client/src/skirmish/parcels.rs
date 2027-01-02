//! The parcel in the middle of a skirmish: it falls, lies there with its
//! contents written over it, and Le Chat has something to say about it.

use bevy::prelude::*;

use cc_core::components::{Faction, Position};
use cc_core::coords::{GridPos, WorldPos, depth_z};
use cc_core::map::GameMap;
use cc_sim::campaign::air::{self, Air, Chatter};
use cc_sim::campaign::triggers::Manner;
use cc_sim::resources::MapResource;
use cc_sim::systems::parcel_system::{PARCEL_FOOD, Parcel, ParcelNews};
use cc_voice::words::places::find_places;

use super::{SkirmishSetup, Turns};
use crate::LOCAL_PLAYER;
use crate::audio::{PlaySound, Sound};
use crate::input::orders::food_word;
use crate::renderer::fog::FogOfWar;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::minimap::{GIFT, MinimapPings};
use crate::ui::under_attack::{Loss, Losses};

const SIZE: f32 = 58.0;
/// It falls from so high, in map pixels, for so long.
const HEIGHT: f32 = 520.0;
const FALL_SECS: f32 = 0.7;
/// Over the fog where nobody of ours looks: everybody knows where it lies.
const OVER_THE_FOG: f32 = 101.5;
const ABOVE: f32 = 46.0;

const FELL: [&str; 5] = [
    "A parcel {where}. Whoever stands on it signs for it.",
    "A parcel {where}. It says THIS WAY UP. It didn't listen.",
    "A parcel {where}. No return address, so it's ours.",
    "The courier threw a parcel {where}. Five stars.",
    "A parcel {where}. Nobody ordered it.",
];
const OURS: [&str; 4] = [
    "The card says \"for Kevin\". Sorry, Kevin.",
    "{much}, and a box. Mostly I wanted the box.",
    "{much}, all ours. I signed with a paw.",
    "Ours. I'm already sitting in it.",
];
const THEIRS: [&str; 4] = [
    "They took the parcel. I had plans for that box.",
    "They signed for our parcel. With our name.",
    "The parcel is theirs. They even took the tape.",
    "They were faster. There is always another parcel.",
];

/// How much longer it falls, in seconds.
#[derive(Component)]
pub struct Falls(f32);

#[derive(Component)]
pub struct Contents;

fn much(mine: Faction) -> String {
    format!("{PARCEL_FOOD} {}", food_word(mine))
}

pub fn draw_parcels(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    assets: Res<AssetServer>,
    setup: Res<SkirmishSetup>,
    fog: Option<Res<FogOfWar>>,
    eye: Single<&Projection, With<Camera2d>>,
    new: Query<(Entity, &Position), Added<Parcel>>,
    mut lying: Query<(&Position, &mut Falls, &mut Transform), (With<Parcel>, Without<Contents>)>,
    mut signs: Query<&mut Transform, With<Contents>>,
) {
    for (parcel, at) in &new {
        let sign = (
            Contents,
            Text2d::new(much(setup.mine)),
            TextFont { font_size: 17.0, ..default() },
            TextColor(Color::srgb(1.0, 0.88, 0.52)),
            bevy::sprite::Text2dShadow { offset: Vec2::new(1.5, -1.5), color: Color::BLACK },
            Transform::from_xyz(0.0, ABOVE, 0.5),
        );
        commands
            .entity(parcel)
            .insert((
                Falls(FALL_SECS),
                Sprite {
                    image: assets.load("sprites/resources/parcel.png"),
                    custom_size: Some(Vec2::splat(SIZE)),
                    ..default()
                },
                Transform::from_translation(on_ground(&map.map, at.world).extend(OVER_THE_FOG)),
            ))
            .with_child(sign);
    }
    for (at, mut falls, mut place) in &mut lying {
        falls.0 = (falls.0 - time.delta_secs()).max(0.0);
        let left = falls.0 / FALL_SECS;
        let seen = fog.as_ref().is_none_or(|f| f.in_sight(at.world.to_grid()));
        let z = if seen && left == 0.0 { depth_z(at.world) } else { OVER_THE_FOG };
        let foot = on_ground(&map.map, at.world) + Vec2::Y * (SIZE * 0.28 + HEIGHT * left * (2.0 - left));
        place.set_if_neq(Transform::from_translation(foot.extend(z)));
    }
    let Projection::Orthographic(lens) = *eye else { return };
    for mut sign in &mut signs {
        sign.scale = Vec3::splat(lens.scale.max(0.8));
    }
}

/// "At the ford", or where it is on the map.
fn whereabouts(map: &GameMap, at: GridPos) -> String {
    let near = find_places(map, &[]).into_iter().filter_map(|place| {
        let far = place.tiles.iter().map(|t| (t.x - at.x).abs().max((t.y - at.y).abs())).min()?;
        (far <= 3).then_some((far, place.name))
    });
    near.min().map_or("in the middle".into(), |(_, name)| format!("at {name}"))
}

pub fn tell_of_parcels(
    mut news: MessageReader<ParcelNews>,
    map: Res<MapResource>,
    setup: Res<SkirmishSetup>,
    (mut turns, mut notices): (ResMut<Turns>, ResMut<Losses>),
    (mut air, chatter): (ResMut<Air>, Res<Chatter>),
    mut fallen: Local<usize>,
    mut pings: Option<ResMut<MinimapPings>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    for news in news.read() {
        // The notice is for who wants to go there, or need not any more.
        let (at, of, lines, sound, notice): (_, _, &[&str], _, _) = match *news {
            ParcelNews::Fell { at } => {
                *fallen += 1;
                (at, "parcel", &FELL, Sound::Thump, Some(format!("Parcel: {}", much(setup.mine))))
            }
            ParcelNews::Taken { at, by: LOCAL_PLAYER } => (at, "ours", &OURS, Sound::Objective, None),
            ParcelNews::Taken { at, .. } => (at, "theirs", &THEIRS, Sound::Hairball, Some("They have the parcel".into())),
        };
        let fell = of == "parcel";
        // One line for each is enough: for one when it falls, for the next when somebody has it.
        if *chatter == Chatter::All || fell == (*fallen % 2 == 1) {
            let line = turns.next(of, lines).replace("{where}", &whereabouts(&map.map, at)).replace("{much}", &much(setup.mine));
            air.hear(&[air::line("Le Chat", line)], Manner::Talk);
        }
        sounds.write(PlaySound::new(sound));
        if let Some(told) = notice {
            notices.0.push(Loss { told, at: WorldPos::from_grid(at), good: fell });
        }
        if let Some(pings) = pings.as_mut() {
            pings.add(WorldPos::from_grid(at), GIFT);
        }
    }
}
