//! The minimap: the whole map as the camera shows it, small. Same direction,
//! same colours, so left on it is left on the screen.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::UiGlobalTransform;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    Backdrop, Building, Dead, Health, Owner, Position, ResourceDeposit, Selected, UnitType,
};
use cc_core::coords::{
    GridPos, ScreenPos, TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos, screen_to_world, world_to_screen,
};
use cc_core::map::GameMap;
use cc_core::terrain::{FLAG_LAVA, FLAG_TOXIC, FLAG_WATER_CONVERTED, TerrainType};
use cc_sim::systems::parcel_system::Parcel;
use cc_sim::campaign::contacts::{Proven, Unproven};
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{CommandQueue, MapResource};

use super::camera::View;
use super::fog::FogOfWar;
use super::ground::GroundChanges;
use super::ground::mesh::Floor;
use super::ground::palette::look;
use super::ground::relief::tile_at;
use super::voice_ping::VoicePing;
use crate::LOCAL_PLAYER;
use crate::input::InputMode;
use crate::ui::kit::Fit;

/// Distance from the lower left corner of the window, in logical pixels.
const MARGIN: f32 = 10.0;
/// Size on the screen. A map of any shape seen at the camera's angle is twice as
/// wide as high.
const SIZE: Vec2 = Vec2::new(216.0, 108.0);
/// The same on a phone.
const SIZE_SMALL: Vec2 = Vec2::new(152.0, 76.0);
/// Space between the map and the edge of its panel.
pub const PADDING: f32 = 5.0;
/// Pixels of the picture per logical pixel.
const SHARPNESS: f32 = 2.0;
/// Seconds between two pictures.
const REDRAW: f32 = 0.2;
/// How long a ping shows, in seconds.
const PING_TIME: f32 = 2.4;
/// No second alarm from a place this close (tiles) while one still shows.
const ALARM_SPACING: f32 = 8.0;

const MINE: [u8; 3] = [98, 196, 255];
const THEIRS: [u8; 3] = [255, 92, 80];
const BYSTANDER: [u8; 3] = [220, 214, 190];
const DEPOSIT: [u8; 3] = [240, 208, 96];
pub const ALARM: [u8; 3] = [255, 70, 60];
/// Where helpers arrive.
pub const HELP: [u8; 3] = [115, 217, 199];
const VOICE: [u8; 3] = [255, 217, 77];
/// Enemies that are only heard.
pub const FOES: [u8; 3] = [255, 142, 52];
/// Where Claude sends somebody (`selection::CLAUDE`).
pub const CLAUDE: [u8; 3] = [184, 120, 255];
/// A parcel.
pub const GIFT: [u8; 3] = [255, 236, 150];
const OUTLINE: [u8; 3] = [16, 20, 28];

/// The minimap's panel. Its first child is the picture.
#[derive(Component)]
pub struct MinimapNode;

/// The rectangle that shows what the camera sees.
#[derive(Component)]
pub struct MinimapFrame;

/// Set while a press that began on the minimap lasts; the mouse code then
/// leaves it alone.
#[derive(Resource, Default)]
pub struct MinimapClickConsumed(pub bool);

/// Places the minimap calls attention to.
#[derive(Resource, Default)]
pub struct MinimapPings(Vec<Ping>);

struct Ping {
    at: WorldPos,
    colour: [u8; 3],
    age: f32,
}

impl MinimapPings {
    /// Where the player's own are being hit, the latest first.
    pub fn alarms(&self) -> impl Iterator<Item = WorldPos> + '_ {
        self.0.iter().rev().filter(|p| p.colour == ALARM).map(|p| p.at)
    }

    pub fn add(&mut self, at: WorldPos, colour: [u8; 3]) {
        self.0.push(Ping { at, colour, age: 0.0 });
    }
}

/// The picture and what it is painted from.
#[derive(Resource)]
pub struct Minimap {
    image: Handle<Image>,
    /// Size of the map in tiles.
    map: Vec2,
    /// Per pixel, the tile under it (`NO_TILE` outside the map) and its colour.
    ground: Vec<(u32, [u8; 3])>,
    /// The ground under the fog as it was last painted, and for which fog.
    painted: Vec<u8>,
    painted_for: Option<(u32, bool, u32)>,
    since_redraw: f32,
}

const NO_TILE: u32 = u32::MAX;

/// Where on the minimap a map point lies: 0 to 1 from its left and its top.
pub fn to_minimap(map: Vec2, at: WorldPos) -> Vec2 {
    let s = world_to_screen(at);
    from_screen(map, Vec2::new(s.x, s.y))
}

/// The same for a point of the flat screen plane, y down.
fn from_screen(map: Vec2, s: Vec2) -> Vec2 {
    let tiles = map.x + map.y;
    Vec2::new(
        (s.x / TILE_HALF_WIDTH + map.y) / tiles,
        (s.y / TILE_HALF_HEIGHT + 1.0) / tiles,
    )
}

fn to_screen(map: Vec2, at: Vec2) -> Vec2 {
    let tiles = map.x + map.y;
    Vec2::new(
        (at.x * tiles - map.y) * TILE_HALF_WIDTH,
        (at.y * tiles - 1.0) * TILE_HALF_HEIGHT,
    )
}

/// Its size in this window.
pub fn drawn_size(fit: Fit) -> Vec2 {
    if fit.small() { SIZE_SMALL } else { SIZE }
}

fn picture_size() -> (u32, u32) {
    ((SIZE.x * SHARPNESS) as u32, (SIZE.y * SHARPNESS) as u32)
}

/// Colour of a tile on the minimap: the ground's own, lighter the higher it
/// lies, dark where nobody can walk.
fn tile_colour(map: &GameMap, floor: &Floor, at: GridPos) -> [u8; 3] {
    let Some(tile) = map.get(at) else {
        return OUTLINE;
    };
    let kind = match tile.effective_terrain() {
        // The rim of rock looks the same everywhere; show what it stands on, darker.
        TerrainType::Rock => return look(TerrainType::Rock).base.map(|c| (f32::from(c) * 0.62) as u8),
        kind => floor.get(at.x, at.y).map_or(kind, |f| f.0),
    };
    let bright = 0.88 + 0.09 * f32::from(tile.elevation);
    look(kind).base.map(|c| (f32::from(c) * bright).min(255.0) as u8)
}

/// Per pixel of the picture, the tile under it and its colour.
fn ground_of(map: &GameMap) -> Vec<(u32, [u8; 3])> {
    let size = Vec2::new(map.width as f32, map.height as f32);
    let floor = Floor::new(map);
    let (w, h) = picture_size();
    (0..w * h)
        .map(|i| {
            let at = Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) / Vec2::new(w as f32, h as f32);
            let s = to_screen(size, at);
            let tile = tile_at(screen_to_world(ScreenPos { x: s.x, y: s.y }));
            if map.in_bounds(tile) {
                ((tile.y as u32) * map.width + tile.x as u32, tile_colour(map, &floor, tile))
            } else {
                (NO_TILE, [0; 3])
            }
        })
        .collect()
}

fn empty_picture() -> Image {
    let (width, height) = picture_size();
    let mut image = Image::new_fill(
        Extent3d { width, height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// A whole map as the minimap shows it, without fog, to choose it by.
pub fn picture_of(map: &GameMap) -> Image {
    let mut image = empty_picture();
    if let Some(data) = image.data.as_mut() {
        for (texel, (tile, [r, g, b])) in data.chunks_exact_mut(4).zip(ground_of(map)) {
            if tile != NO_TILE {
                texel.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    image
}

pub fn setup_minimap(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    map_res: Res<MapResource>,
) {
    let map = &map_res.map;
    let size = Vec2::new(map.width as f32, map.height as f32);
    let (w, h) = picture_size();
    let ground = ground_of(map);
    let image = empty_picture();
    let image = images.add(image);
    commands.insert_resource(Minimap {
        image: image.clone(),
        map: size,
        ground,
        painted: vec![0; (w * h * 4) as usize],
        painted_for: None,
        since_redraw: REDRAW,
    });
    commands.insert_resource(MinimapPings::default());

    commands
        .spawn((
            MinimapNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(MARGIN),
                bottom: Val::Px(MARGIN),
                width: Val::Px(SIZE.x + 2.0 * PADDING),
                height: Val::Px(SIZE.y + 2.0 * PADDING),
                padding: UiRect::all(Val::Px(PADDING)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            ZIndex(100),
            BackgroundColor(Color::srgba(0.05, 0.065, 0.09, 0.82)),
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    ImageNode::new(image),
                    Node { width: Val::Px(SIZE.x), height: Val::Px(SIZE.y), ..default() },
                ))
                .with_child((
                    MinimapFrame,
                    Node {
                        position_type: PositionType::Absolute,
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.9)),
                ));
        });
}

/// A hidden minimap (the strait hides it) neither repaints nor takes clicks.
fn is_hidden(node: &Query<&Visibility, With<MinimapNode>>) -> bool {
    node.iter().any(|v| *v == Visibility::Hidden)
}

/// Keep the frame on what the camera sees.
pub fn move_minimap_frame(
    minimap: Option<Res<Minimap>>,
    fit: Res<Fit>,
    camera: Single<(Ref<Transform>, Ref<Projection>), With<Camera2d>>,
    mut frame: Query<(&mut Node, Ref<MinimapFrame>)>,
) {
    let (Some(minimap), Ok((mut node, frame))) = (minimap, frame.single_mut()) else {
        return;
    };
    let (transform, projection) = &*camera;
    if !(transform.is_changed() || projection.is_changed() || frame.is_added() || fit.is_changed()) {
        return;
    }
    let Projection::Orthographic(view) = &**projection else {
        return;
    };
    // `area` already holds the zoom.
    let half = view.area.half_size();
    let middle = Vec2::new(transform.translation.x, -transform.translation.y);
    let size = drawn_size(*fit);
    let from = from_screen(minimap.map, middle - half) * size;
    let to = from_screen(minimap.map, middle + half) * size;
    let px = |v: f32| Val::Px((v * 2.0).round() / 2.0);
    let place = [px(from.x), px(from.y), px(to.x - from.x), px(to.y - from.y)];
    if [node.left, node.top, node.width, node.height] != place {
        [node.left, node.top, node.width, node.height] = place;
    }
}

/// Raise an alarm where the player's own are hit, and show voice pings.
pub fn collect_minimap_pings(
    mut pings: Option<ResMut<MinimapPings>>,
    voice: Query<&Transform, Added<VoicePing>>,
    mine: Query<(Entity, &Position, &Owner, &Health), Changed<Health>>,
    mut health: Local<std::collections::HashMap<Entity, cc_core::math::Fixed>>,
) {
    let Some(pings) = pings.as_mut() else {
        return;
    };
    for at in voice.iter() {
        let at = screen_to_world(ScreenPos { x: at.translation.x, y: -at.translation.y });
        pings.add(at, VOICE);
    }
    for (entity, at, owner, now) in mine.iter() {
        if owner.player_id != LOCAL_PLAYER {
            continue;
        }
        let before = health.insert(entity, now.current);
        if before.is_none_or(|before| now.current >= before) {
            continue;
        }
        let near = |ping: &Ping| {
            let dx = (ping.at.x - at.world.x).to_num::<f32>();
            let dy = (ping.at.y - at.world.y).to_num::<f32>();
            ping.colour == ALARM && dx.hypot(dy) < ALARM_SPACING
        };
        if !pings.0.iter().any(near) {
            pings.add(at.world, ALARM);
        }
    }
}

struct Canvas<'a> {
    data: &'a mut [u8],
    size: Vec2,
}

impl Canvas<'_> {
    /// Fill the pixels around `middle` (0 to 1) for which `inside` gives a
    /// colour, as a function of the offset in pixels.
    fn paint(&mut self, middle: Vec2, reach: f32, inside: impl Fn(Vec2) -> Option<[u8; 3]>) {
        let middle = middle * self.size;
        let from = (middle - reach).floor().max(Vec2::ZERO);
        let to = (middle + reach).ceil().min(self.size - 1.0);
        for y in from.y as i32..=to.y as i32 {
            for x in from.x as i32..=to.x as i32 {
                let offset = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - middle;
                if let Some([r, g, b]) = inside(offset) {
                    let i = (y as usize * self.size.x as usize + x as usize) * 4;
                    self.data[i..i + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }

    fn dot(&mut self, middle: Vec2, radius: f32, colour: [u8; 3]) {
        self.paint(middle, radius + 1.5, |o| match o.length() {
            d if d <= radius => Some(colour),
            d if d <= radius + 1.5 => Some(OUTLINE),
            _ => None,
        });
    }

    fn square(&mut self, middle: Vec2, radius: f32, colour: [u8; 3]) {
        self.paint(middle, radius + 1.5, |o| match o.abs().max_element() {
            d if d <= radius => Some(colour),
            d if d <= radius + 1.5 => Some(OUTLINE),
            _ => None,
        });
    }

    fn cross(&mut self, middle: Vec2, radius: f32, colour: [u8; 3]) {
        self.paint(middle, radius + 1.5, |o| {
            let off = (o.x.abs() - o.y.abs()).abs();
            match o.abs().max_element() <= radius + 1.5 {
                true if off <= 2.0 => Some(colour),
                true if off <= 3.6 => Some(OUTLINE),
                _ => None,
            }
        });
    }

    fn ring(&mut self, middle: Vec2, radius: f32, colour: [u8; 3]) {
        self.paint(middle, radius + 1.5, |o| ((o.length() - radius).abs() <= 1.5).then_some(colour));
    }
}

/// The ground, darker where it is only remembered and darker still where nobody
/// has been.
fn paint_ground(picture: &mut [u8], ground: &[(u32, [u8; 3])], fog: &FogOfWar, map: &GameMap) {
    let light: Vec<u32> = (0..fog.visible.len())
        .map(|i| match (!fog.enabled || fog.visible[i], fog.explored[i]) {
            (true, _) => 256,
            (_, true) => 170,
            _ => 104,
        })
        .collect();
    let changed: Vec<Option<[u8; 3]>> = map
        .tiles()
        .iter()
        .map(|t| match t.dynamic_flags {
            f if f & FLAG_LAVA != 0 => Some([255, 122, 40]),
            f if f & FLAG_TOXIC != 0 => Some([170, 196, 60]),
            f if f & FLAG_WATER_CONVERTED != 0 => Some(look(TerrainType::Water).base),
            _ => None,
        })
        .collect();
    for (texel, &(tile, colour)) in picture.chunks_exact_mut(4).zip(ground) {
        if tile != NO_TILE {
            let [r, g, b] = changed.get(tile as usize).copied().flatten().unwrap_or(colour);
            let light = light.get(tile as usize).copied().unwrap_or(256);
            let lit = |c: u8| ((u32::from(c) * light) >> 8) as u8;
            texel.copy_from_slice(&[lit(r), lit(g), lit(b), 255]);
        }
    }
}

/// Paint the picture: ground, fog, deposits, buildings, units, pings.
#[allow(clippy::type_complexity)]
pub fn update_minimap(
    time: Res<Time<Real>>,
    minimap: Option<ResMut<Minimap>>,
    pings: Option<ResMut<MinimapPings>>,
    fog: Res<FogOfWar>,
    map_res: Res<MapResource>,
    changes: Res<GroundChanges>,
    mut images: ResMut<Assets<Image>>,
    units: Query<
        (&Position, &Owner, Has<Unproven>, Has<Proven>, Has<Backdrop>),
        (With<UnitType>, Without<Dead>),
    >,
    buildings: Query<(&Position, &Owner), (With<Building>, Without<Dead>)>,
    deposits: Query<&Position, With<ResourceDeposit>>,
    parcels: Query<&Position, With<Parcel>>,
    campaign: Option<Res<CampaignState>>,
    node: Query<&Visibility, With<MinimapNode>>,
) {
    let (Some(mut minimap), Some(mut pings)) = (minimap, pings) else {
        return;
    };
    for ping in &mut pings.0 {
        ping.age += time.delta_secs();
    }
    pings.0.retain(|p| p.age < PING_TIME);
    minimap.since_redraw += time.delta_secs();
    let wait = if pings.0.is_empty() { REDRAW } else { REDRAW / 2.0 };
    if minimap.since_redraw < wait || is_hidden(&node) {
        return;
    }
    minimap.since_redraw = 0.0;
    let Some(data) = images.get_mut(&minimap.image).and_then(|i| i.data.as_mut()) else {
        return;
    };

    let minimap = &mut *minimap;
    let seen = (fog.version, fog.enabled, changes.version);
    if minimap.painted_for != Some(seen) {
        minimap.painted_for = Some(seen);
        paint_ground(&mut minimap.painted, &minimap.ground, &fog, &map_res.map);
    }
    data.copy_from_slice(&minimap.painted);

    let (w, h) = picture_size();
    let mut canvas = Canvas { data, size: Vec2::new(w as f32, h as f32) };
    let colour = |owner: &Owner| if owner.player_id == LOCAL_PLAYER { MINE } else { THEIRS };
    for at in deposits.iter().filter(|at| fog.known(tile_at(at.world))) {
        canvas.square(to_minimap(minimap.map, at.world), 2.5, DEPOSIT);
    }
    for at in &parcels {
        canvas.square(to_minimap(minimap.map, at.world), 6.5, GIFT);
    }
    for (at, owner) in buildings.iter() {
        if owner.player_id == LOCAL_PLAYER || fog.known(tile_at(at.world)) {
            canvas.square(to_minimap(minimap.map, at.world), 5.5, colour(owner));
        }
    }
    for mine_now in [false, true] {
        for (at, owner, unproven, proven, only_seen) in units.iter() {
            let mine = owner.player_id == LOCAL_PLAYER;
            if mine == mine_now && (mine || proven || fog.in_sight(tile_at(at.world))) {
                let colour = if only_seen && !mine { BYSTANDER } else { colour(owner) };
                canvas.dot(to_minimap(minimap.map, at.world), 4.5, colour);
            } else if mine == mine_now && unproven {
                // Said to be there: a hollow mark.
                canvas.ring(to_minimap(minimap.map, at.world), 3.5, THEIRS);
            }
        }
    }
    for yard in crate::yard_view::lost_yards(campaign.as_deref()) {
        canvas.cross(to_minimap(minimap.map, WorldPos::from_grid(yard.at)), 7.0, ALARM);
    }
    for ping in &pings.0 {
        // Three rings that close in on the place.
        let phase = (ping.age / PING_TIME * 3.0).fract();
        canvas.ring(to_minimap(minimap.map, ping.at), 26.0 - 20.0 * phase, ping.colour);
    }
}

/// A press on the minimap moves the camera there, and dragging goes on moving
/// it. Runs before the mouse code, which leaves such a press alone.
pub fn minimap_click(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    minimap: Option<Res<Minimap>>,
    fit: Option<Res<Fit>>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
    mut consumed: ResMut<MinimapClickConsumed>,
    panel: Query<(&Visibility, &Children), With<MinimapNode>>,
    picture: Query<(&ComputedNode, &UiGlobalTransform)>,
    (mut mode, mut queue, mut whose): (ResMut<InputMode>, ResMut<CommandQueue>, ResMut<View>),
    selected: Query<(Entity, &Owner), (With<Selected>, With<UnitType>)>,
    mut ordered: Local<bool>,
) {
    let picture = panel
        .iter()
        .find(|(visibility, _)| **visibility != Visibility::Hidden)
        .and_then(|(_, children)| picture.get(*children.first()?).ok());
    let (Some(minimap), Some((node, place))) = (minimap, picture) else {
        consumed.0 = false;
        return;
    };
    // The button that gave an order does not drag the view as well.
    *ordered &= mouse.pressed(MouseButton::Left);
    if *ordered {
        return;
    }
    // An order on the small map is an order to the place it shows.
    let attack = *mode == InputMode::AttackMove && mouse.just_pressed(MouseButton::Left);
    if (attack || mouse.just_pressed(MouseButton::Right))
        && let Some(cursor) = window.physical_cursor_position()
    {
        let at = (cursor - place.translation) / node.size() + 0.5;
        if at.min_element() >= 0.0 && at.max_element() <= 1.0 {
            consumed.0 = true;
            let s = to_screen(minimap.map, at);
            let tile = screen_to_world(ScreenPos { x: s.x, y: s.y }).to_grid();
            let target = GridPos::new(
                tile.x.clamp(0, minimap.map.x as i32 - 1),
                tile.y.clamp(0, minimap.map.y as i32 - 1),
            );
            let mine = selected.iter().filter(|(_, o)| o.player_id == LOCAL_PLAYER);
            let unit_ids: Vec<EntityId> = mine.map(|(e, _)| EntityId::from_entity(e)).collect();
            if !unit_ids.is_empty() {
                queue.push(if attack {
                    GameCommand::AttackMove { unit_ids, target }
                } else {
                    GameCommand::Move { unit_ids, target }
                });
            }
            if attack {
                *mode = InputMode::Normal;
                *ordered = true;
            }
            return;
        }
    }
    // On a slow computer a whole click fits into one frame.
    let pressed = mouse.just_pressed(MouseButton::Left);
    if mouse.just_released(MouseButton::Left) && !pressed {
        // The mouse code still has to see this frame's release as ours.
        return;
    }
    if !mouse.pressed(MouseButton::Left) && !pressed {
        consumed.0 = false;
        return;
    }
    // In real pixels, which hold for every size the screens are drawn at.
    let Some(cursor) = window.physical_cursor_position() else {
        return;
    };
    let at = (cursor - place.translation) / node.size() + 0.5;
    if pressed {
        consumed.0 = at.min_element() >= 0.0 && at.max_element() <= 1.0;
    }
    if !consumed.0 {
        return;
    }
    let to = to_screen(minimap.map, at.clamp(Vec2::ZERO, Vec2::ONE));
    let (ref mut eye, projection) = *camera;
    let off = match (fit, projection) {
        (Some(fit), Projection::Orthographic(lens)) => fit.free(&window).middle * lens.scale,
        _ => Vec2::ZERO,
    };
    eye.translation.x = to.x - off.x;
    eye.translation.y = -to.y - off.y;
    whose.hold();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_on_the_minimap_is_the_place_on_the_map() {
        for (w, h) in [(48.0, 48.0), (96.0, 60.0), (48.0, 64.0)] {
            let map = Vec2::new(w, h);
            for (x, y) in [(0, 0), (47, 0), (0, 47), (20, 31)] {
                let tile = GridPos::new(x, y);
                let at = to_minimap(map, WorldPos::from_grid(tile));
                assert!(at.min_element() > 0.0 && at.max_element() < 1.0, "{tile:?} is on it");
                let s = to_screen(map, at);
                assert_eq!(tile_at(screen_to_world(ScreenPos { x: s.x, y: s.y })), tile);
            }
        }
    }

    /// Regression: on a slow computer press and release come in one frame. The
    /// small map did not take such a click for its own, so the mouse code took
    /// it for a click on the map and dropped the selection.
    #[test]
    fn a_click_within_one_frame_belongs_to_the_minimap() {
        let mut app = App::new();
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(60.0, 60.0)));
        app.world_mut().spawn(window);
        let camera = app.world_mut().spawn((Camera2d, Transform::default())).id();
        let node = ComputedNode { size: Vec2::splat(100.0), ..default() };
        let place = UiGlobalTransform::from_translation(Vec2::splat(50.0));
        let picture = app.world_mut().spawn((node, place)).id();
        app.world_mut().spawn((MinimapNode, Visibility::Inherited)).add_child(picture);
        let minimap = Minimap {
            image: Handle::default(),
            map: Vec2::splat(48.0),
            ground: Vec::new(),
            painted: Vec::new(),
            painted_for: None,
            since_redraw: 0.0,
        };
        app.insert_resource(minimap)
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<MinimapClickConsumed>()
            .init_resource::<InputMode>()
            .init_resource::<CommandQueue>()
            .init_resource::<View>()
            .add_systems(Update, minimap_click);

        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Left);
        mouse.release(MouseButton::Left);
        app.update();
        assert!(app.world().resource::<MinimapClickConsumed>().0, "the map must not see this click");
        assert_ne!(app.world().get::<Transform>(camera).unwrap().translation, Vec3::ZERO, "the view goes there");

        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        app.update();
        assert!(!app.world().resource::<MinimapClickConsumed>().0, "the next click is free again");
    }
}
