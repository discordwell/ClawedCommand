//! Says what of the player's is hit out of view, over the small map. A click on
//! it goes there, and so does [`KEY`].

use bevy::prelude::*;

use cc_core::components::{Building, Dead, HeroIdentity, Look, Owner, Position, UnitType};
use cc_core::coords::WorldPos;
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{GameState, MapResource};

use cc_voice::pipeline::VoiceKeysBlocked;

use super::kit;
use super::voice_hud::key_label;
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::input::orders::OrderCard;
use crate::renderer::camera::View;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::minimap::MinimapPings;
use crate::who::Who;

/// "Find them." Not Space, which is for yelling. An order on offer that has the
/// same key goes before it.
const KEY: KeyCode = KeyCode::KeyF;

/// Stays so long after the last hit.
const STAYS_SECS: f32 = 5.0;
/// A named place answers for what is hit this near to it, in tiles.
const PLACE_REACH: f32 = 6.0;

/// Enemies this near to who is hit are in it (tiles), and so many are an army
/// and no scout.
pub const NEAR_A_HIT: i32 = 8;
pub const A_LOT: usize = 5;

#[derive(Component)]
pub struct Notice;

#[derive(Component)]
pub struct NoticeText;

#[derive(Component)]
pub struct NoticeKey;

/// The letters for a scout or two, and the ground for an army.
const SCOUT: Color = Color::srgb(1.0, 0.72, 0.36);
const ARMY: Color = Color::srgba(0.62, 0.08, 0.06, 0.96);

/// Where it happens and how long it is still told.
#[derive(Default)]
pub struct Alarm {
    at: Option<WorldPos>,
    left: f32,
    /// Told also when it is in view: something is gone for good.
    loss: bool,
    /// How many enemies are in it.
    many: usize,
}

/// What was lost or given up, and where. It is told before any attack.
#[derive(Resource, Default)]
pub struct Losses(pub Vec<Loss>);

pub struct Loss {
    pub told: String,
    pub at: WorldPos,
    /// It is no loss at all: something came back.
    pub good: bool,
}

/// How long a loss is told.
const LOSS_SECS: f32 = 7.0;

pub fn spawn_notice(mut commands: Commands) {
    commands.spawn((
        Notice,
        Button,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
            column_gap: Val::Px(10.0),
            align_items: AlignItems::Center,
            border: UiRect::left(Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(kit::PANEL),
        BorderColor::all(kit::RED),
        Visibility::Hidden,
        // Over the arrow, which may point the same way.
        ZIndex(45),
        children![
            (NoticeText, kit::Letters(15.0, 12.0), kit::label("", 15.0, kit::RED)),
            (NoticeKey, kit::KeyName, kit::label(key_label(KEY), 11.0, kit::FAINT)),
        ],
    ));
}

fn tiles_apart(a: WorldPos, b: WorldPos) -> f32 {
    (a.x - b.x).to_num::<f32>().hypot((a.y - b.y).to_num::<f32>())
}

pub fn tell_of_attacks(
    time: Res<Time<Real>>,
    pings: Option<Res<MinimapPings>>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    map: Res<MapResource>,
    window: Single<&Window>,
    (fit, curtain): (Res<kit::Fit>, Res<super::stage::InScene>),
    buildings: Query<(&Position, &Owner, &Building), Without<Dead>>,
    units: Query<(&Position, &Owner, &UnitType, Option<&HeroIdentity>, Option<&Look>), Without<Dead>>,
    (mut camera, mut whose): (Single<(&mut Transform, &Projection), With<Camera2d>>, ResMut<View>),
    mut notice: Single<(&mut Visibility, Ref<Interaction>, &mut BackgroundColor), With<Notice>>,
    text: Single<(&mut Text, &mut TextColor), With<NoticeText>>,
    mut edge: Single<&mut BorderColor, With<Notice>>,
    (mut alarm, mut losses): (Local<Alarm>, ResMut<Losses>),
    (game, keys, card, typing): (Res<GameState>, Res<ButtonInput<KeyCode>>, Res<OrderCard>, Res<VoiceKeysBlocked>),
    mut name: Single<&mut Text, (With<NoticeKey>, Without<NoticeText>)>,
) {
    let label = key_label(KEY);
    let (mut text, mut ink) = text.into_inner();
    let (ref mut eye, projection) = *camera;
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    let free = fit.free(&window);
    let half = free.size * lens.scale * 0.45;
    let middle_off = free.middle * lens.scale;
    let here = eye.translation.truncate() + middle_off;
    let out_of_view = |at: WorldPos| (on_ground(&map.map, at) - here).abs().cmpgt(half).any();
    // Nor is there anything to save when it is over.
    let scene = explore.is_some_and(|e| e.is_scene) || crate::moments::over(&game, &campaign).is_some();

    alarm.left -= time.delta_secs();
    let hit = pings.iter().flat_map(|p| p.alarms()).find(|at| out_of_view(*at));
    if !scene && !(alarm.loss && alarm.left > LOSS_SECS / 2.0) && !losses.0.is_empty() {
        let Loss { told, at, good } = losses.0.remove(0);
        ink.0 = if good { kit::ACCENT } else { kit::RED };
        *alarm = Alarm { at: Some(at), left: LOSS_SECS, loss: true, many: 0 };
        kit::put(&mut text, &told);
    }
    let quiet = !(alarm.loss && alarm.left > 0.0);
    if let Some(at) = hit.filter(|_| !scene && quiet) {
        *alarm = Alarm { at: Some(at), left: STAYS_SECS, loss: false, many: 0 };
        let places = campaign.current_mission.iter().flat_map(|m| &m.places);
        let place = places
            .map(|p| (tiles_apart(WorldPos::from_grid(p.at), at), p.name.clone()))
            .filter(|(far, _)| *far < PLACE_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let near = |p: &Position, o: &Owner| {
            (o.player_id == LOCAL_PLAYER).then(|| tiles_apart(p.world, at)).filter(|far| *far < 3.0)
        };
        let house = buildings
            .iter()
            .filter_map(|(p, o, b)| Some((near(p, o)?, b.kind.display_name().to_string())))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let unit = units
            .iter()
            .filter_map(|(p, o, u, hero, look)| Some((near(p, o)?, Who::new(u.kind, hero, look).name().to_string())))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // The place may be theirs: it is the player's people who are hit there.
        let foes = units.iter().filter(|(p, o, u, ..)| {
            o.player_id != LOCAL_PLAYER && !u.kind.is_worker() && tiles_apart(p.world, at) < NEAR_A_HIT as f32
        });
        alarm.many = foes.count();
        let by = if alarm.many >= A_LOT { format!(" by {}", alarm.many) } else { String::new() };
        let told = match (place, house, unit) {
            (Some((_, place)), Some(_), _) => Some(format!("{place} under attack{by}!")),
            (Some((_, place)), None, Some((_, name))) => Some(format!("{name} under attack{by} at {place}!")),
            (None, Some((_, name)), _) | (None, None, Some((_, name))) => Some(format!("{name} under attack{by}!")),
            _ => None,
        };
        if let Some(told) = told {
            ink.0 = if alarm.many >= A_LOT { Color::WHITE } else { SCOUT };
            kit::put(&mut text, &told);
        }
    }

    let (vis, touch, ground) = &mut *notice;
    let army = !alarm.loss && alarm.many >= A_LOT;
    ground.set_if_neq(BackgroundColor(if army { ARMY } else { kit::PANEL }));
    edge.set_if_neq(BorderColor::all(ink.0));
    let told = alarm.at.filter(|at| alarm.left > 0.0 && !scene && (alarm.loss || out_of_view(*at)));
    // In a scene nobody can go there.
    kit::show(vis, told.is_some() && !curtain.0);
    let taken = card.0.iter().any(|order| order.key == KEY);
    kit::put(&mut name, if taken { "" } else { &label });
    let key = keys.just_pressed(KEY) && !taken && !typing.0 && *game == GameState::Playing && !curtain.0;
    if let Some(at) = told.filter(|_| key || touch.is_changed() && **touch == Interaction::Pressed) {
        eye.translation = (on_ground(&map.map, at) - middle_off).extend(eye.translation.z);
        whose.hold();
        alarm.left = 0.0;
    }
}
