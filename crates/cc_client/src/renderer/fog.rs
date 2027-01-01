//! Fog of war: which tiles the player sees, one sheet of fog over the map, and
//! enemies out of sight.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use cc_core::components::{Backdrop, Building, GridCell, Owner, Position, UnitType, VisibleThroughFog};
use cc_core::coords::{GridPos, TILE_HALF_HEIGHT, TILE_HALF_WIDTH};
use cc_core::mission::FocusTarget;
use cc_sim::campaign::instincts::Lookout;
use cc_sim::campaign::mutator_state::FogState;
use cc_sim::resources::MapResource;

use super::ground::detail::Detail;
use super::ground::relief::tile_at;
use super::ground::{GroundNoise, MapVisual};
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::ui::goals::GoalLine;

/// Above everything in the world, below the user interface.
const FOG_Z: f32 = 100.0;
/// The sheet reaches this many tiles past the map, over the crests at its rim.
const MARGIN: f32 = 4.0;
/// How far units and buildings see, in tiles: what scripts and the commander
/// are told as well (`cc_agent::snapshot::SIGHT_RANGE_UNIT` and `_BUILDING`).
const UNIT_SIGHT: i32 = 8;
const BUILDING_SIGHT: i32 = 6;
/// How often the picture of the fog is redrawn while it changes, in seconds.
const REDRAW: f32 = 1.0 / 20.0;
/// How long fog takes to lift or to settle, in seconds.
const FADE: f32 = 0.35;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct FogMaterial {
    #[uniform(0)]
    colour: Vec4,
    #[uniform(0)]
    size: Vec4,
    #[texture(1)]
    #[sampler(2)]
    sight: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    noise: Handle<Image>,
}

impl Material2d for FogMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://cc_client/renderer/fog.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

impl FogMaterial {
    pub fn set_plain(&mut self, plain: bool) {
        self.size.z = f32::from(u8::from(plain));
    }
}

pub struct FogPlugin;

impl Plugin for FogPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fog.wgsl");
        app.add_plugins(Material2dPlugin::<FogMaterial>::default())
            .init_resource::<FogOfWar>()
            .add_systems(
                Update,
                (toggle_fog_hotkey, update_fog_visibility, draw_fog, hide_enemies_in_fog).chain(),
            );
    }
}

/// What the player sees of the map, one entry per tile, row by row.
#[derive(Resource)]
pub struct FogOfWar {
    /// Whether there is any fog on this map.
    pub enabled: bool,
    /// Seen at least once.
    pub explored: Vec<bool>,
    /// In sight of one of the player's units or buildings now.
    pub visible: Vec<bool>,
    pub width: u32,
    pub height: u32,
    /// Where somebody looks from and how far, when `visible` was last worked out.
    lookouts: Vec<(GridPos, i32)>,
    /// Goes up whenever what is seen changes.
    pub version: u32,
    /// What is on the screen: like `explored` and `visible`, but fading.
    shown: Vec<[f32; 2]>,
    /// Seconds since the picture was last redrawn; none before the first time,
    /// which shows everything at once instead of fading in.
    since_redraw: Option<f32>,
    /// Whether the sheet is put away because this map has no fog.
    put_away: bool,
}

impl Default for FogOfWar {
    fn default() -> Self {
        Self {
            enabled: true,
            explored: Vec::new(),
            visible: Vec::new(),
            width: 0,
            height: 0,
            lookouts: Vec::new(),
            version: 0,
            shown: Vec::new(),
            since_redraw: None,
            put_away: false,
        }
    }
}

impl FogOfWar {
    fn index(&self, at: GridPos) -> Option<usize> {
        (at.x >= 0 && at.y >= 0 && (at.x as u32) < self.width && (at.y as u32) < self.height)
            .then(|| at.y as usize * self.width as usize + at.x as usize)
    }

    /// Whether the player sees this tile now.
    pub fn in_sight(&self, at: GridPos) -> bool {
        !self.enabled || self.index(at).is_none_or(|i| self.visible.get(i) != Some(&false))
    }

    /// Whether the player has ever seen this tile.
    pub fn known(&self, at: GridPos) -> bool {
        !self.enabled || self.index(at).is_none_or(|i| self.explored.get(i) != Some(&false))
    }

    /// (ever seen, in sight now) for a tile, as numbers from 0 to 1.
    fn target(&self, i: usize) -> [f32; 2] {
        if self.enabled {
            [f32::from(u8::from(self.explored[i])), f32::from(u8::from(self.visible[i]))]
        } else {
            [1.0, 1.0]
        }
    }
}

/// Start a map unseen, under a fresh sheet of fog.
pub fn spawn_fog(
    mut commands: Commands,
    mut fog: ResMut<FogOfWar>,
    map_res: Res<MapResource>,
    noise: Res<GroundNoise>,
    detail: Res<Detail>,
    backdrop: Res<ClearColor>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let (w, h) = (map_res.map.width, map_res.map.height);
    let tiles = (w * h) as usize;
    *fog = FogOfWar {
        enabled: fog.enabled,
        explored: vec![false; tiles],
        visible: vec![false; tiles],
        shown: vec![[0.0; 2]; tiles],
        width: w,
        height: h,
        version: fog.version + 1,
        ..default()
    };

    let mut sight = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; tiles * 2],
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::default(),
    );
    sight.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });

    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| {
        [
            -0.5 - MARGIN + u * (w as f32 + 2.0 * MARGIN),
            -0.5 - MARGIN + v * (h as f32 + 2.0 * MARGIN),
        ]
    });
    let sheet = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            corners
                .map(|[x, y]| [(x - y) * TILE_HALF_WIDTH, -(x + y) * TILE_HALF_HEIGHT, 0.0])
                .to_vec(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners.to_vec())
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));

    commands.spawn((
        MapVisual,
        Mesh2d(meshes.add(sheet)),
        MeshMaterial2d(materials.add(FogMaterial {
            colour: backdrop.0.to_linear().to_vec4(),
            size: Vec4::new(w as f32, h as f32, detail.plain(), 0.0),
            sight: images.add(sight),
            noise: noise.0.clone(),
        })),
        Transform::from_xyz(0.0, 0.0, FOG_Z),
        NoFrustumCulling,
    ));
}

/// Work out what the player's units and buildings see.
pub fn update_fog_visibility(
    mut fog: ResMut<FogOfWar>,
    fog_state: Option<Res<FogState>>,
    lookouts: Query<(&GridCell, &Owner, Has<Building>), Or<(With<UnitType>, With<Building>)>>,
    explore: Option<Res<ExploreState>>,
    goal: Option<Res<GoalLine>>,
) {
    if !fog.enabled || fog.visible.is_empty() {
        return;
    }
    // Dense fog shortens the view except while it clears.
    let reduction = fog_state.map_or(0, |f| if f.currently_clear { 0 } else { f.vision_reduction });
    let mut from: Vec<(GridPos, i32)> = lookouts
        .iter()
        .filter(|(_, owner, _)| owner.player_id == LOCAL_PLAYER)
        .map(|(cell, _, building)| {
            let sight = if building { BUILDING_SIGHT } else { UNIT_SIGHT };
            (cell.pos, sight - reduction as i32)
        })
        .collect();
    // Where the camera is sent to look there is something to see.
    if let Some(FocusTarget::Pos(place)) = explore.as_ref().and_then(|e| e.camera_target.as_ref()) {
        from.push((*place, UNIT_SIGHT));
    }
    if let Some(at) = goal.and_then(|g| g.lit) {
        from.push((tile_at(at), 2));
    }
    from.sort_by_key(|(at, range)| (at.x, at.y, *range));
    from.dedup();
    if from == fog.lookouts {
        return;
    }

    let fog = &mut *fog;
    fog.visible.fill(false);
    for &(at, range) in &from {
        for dy in -range..=range {
            for dx in -range..=range {
                if dx * dx + dy * dy <= range * range
                    && let Some(i) = fog.index(GridPos::new(at.x + dx, at.y + dy))
                {
                    fog.visible[i] = true;
                    fog.explored[i] = true;
                }
            }
        }
    }
    fog.lookouts = from;
    fog.version += 1;
}

/// Let the sheet of fog follow what is seen.
fn draw_fog(
    time: Res<Time<Real>>,
    mut fog: ResMut<FogOfWar>,
    mut sheet: Query<(&MeshMaterial2d<FogMaterial>, &mut Visibility)>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let fog = &mut *fog;
    let step = match &mut fog.since_redraw {
        None => 1.0,
        Some(passed) => {
            *passed += time.delta_secs();
            if *passed < REDRAW {
                return;
            }
            *passed / FADE
        }
    };
    fog.since_redraw = Some(0.0);
    let mut changed = false;
    for i in 0..fog.shown.len() {
        let target = fog.target(i);
        if fog.shown[i] != target {
            for (now, goal) in fog.shown[i].iter_mut().zip(target) {
                *now += (goal - *now).clamp(-step, step);
            }
            changed = true;
        }
    }
    // A clear sheet over the whole window still costs; without fog there is none.
    let Some((sheet, mut visibility)) = sheet.iter_mut().next() else {
        return;
    };
    let put_away = !fog.enabled && !changed;
    if put_away != fog.put_away {
        fog.put_away = put_away;
        *visibility = if put_away { Visibility::Hidden } else { Visibility::Inherited };
    }
    if !changed {
        return;
    }
    // Asking for the material as well makes Bevy bind the new picture to it.
    let Some(material) = materials.get_mut(&sheet.0) else {
        return;
    };
    if let Some(data) = images.get_mut(&material.sight).and_then(|image| image.data.as_mut()) {
        for (texel, shown) in data.chunks_exact_mut(2).zip(&fog.shown) {
            texel[0] = (shown[0] * 255.0) as u8;
            texel[1] = (shown[1] * 255.0) as u8;
        }
    }
}

/// The player sees no enemy unit outside of sight, and no enemy building in
/// land never seen.
fn hide_enemies_in_fog(
    fog: Res<FogOfWar>,
    mut things: Query<
        (&Position, Ref<Owner>, Has<Building>, Has<Lookout>, Has<Backdrop>, Has<VisibleThroughFog>, &mut Visibility),
        Or<(With<UnitType>, With<Building>)>,
    >,
) {
    for (at, owner, building, looks_out, backdrop, heard, mut visibility) in things.iter_mut() {
        if owner.player_id == LOCAL_PLAYER {
            // Who comes over to the player out of the dark is seen from then on.
            if owner.is_changed() {
                visibility.set_if_neq(Visibility::Inherited);
            }
            continue;
        }
        let tile = tile_at(at.world);
        // A watcher is shown with the ring it watches, and who is only there to
        // be seen wherever one has been. Whom a bat or a shrew has heard is shown too.
        let seen = looks_out || heard || if building || backdrop { fog.known(tile) } else { fog.in_sight(tile) };
        visibility.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// F10: turn the fog off and on.
fn toggle_fog_hotkey(keyboard: Res<ButtonInput<KeyCode>>, mut fog: ResMut<FogOfWar>) {
    if keyboard.just_pressed(KeyCode::F10) {
        fog.enabled = !fog.enabled;
        info!("Fog of war: {}", if fog.enabled { "on" } else { "off" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::components::UnitKind;

    /// Regression: Ironjaw changed sides in the dark and stood beside Kelpie
    /// unseen for the rest of the mission.
    #[test]
    fn who_comes_over_out_of_the_dark_is_seen() {
        let mut world = World::new();
        world.insert_resource(FogOfWar { width: 2, height: 2, visible: vec![false; 4], ..default() });
        let at = Position { world: cc_core::coords::WorldPos::from_grid(GridPos::new(1, 1)) };
        let unit = (at, Owner { player_id: 1 }, UnitType { kind: UnitKind::Ironhide }, Visibility::Inherited);
        let badger = world.spawn(unit).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(hide_enemies_in_fog);
        schedule.run(&mut world);
        assert_eq!(*world.get::<Visibility>(badger).unwrap(), Visibility::Hidden);
        world.get_mut::<Owner>(badger).unwrap().player_id = LOCAL_PLAYER;
        schedule.run(&mut world);
        assert_eq!(*world.get::<Visibility>(badger).unwrap(), Visibility::Inherited);
    }
}
