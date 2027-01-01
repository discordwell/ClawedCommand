//! What the pointer is on in an explore scene: the picture under it, or the
//! tile a thing stands on. The mark under the pointer and a click ask here, so
//! a click does what the mark promised.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::coords::GridPos;

use super::npc::ExploreNpc;
use super::ui::ExploreProp;

/// A spot somebody points at or clicks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub tile: GridPos,
    /// The same in the world as drawn. The arrow at the edge of the window
    /// stands for a far tile and has none.
    pub at: Option<Vec2>,
}

/// Pictures of things and people, to tell which one a spot is on.
#[derive(SystemParam)]
pub struct Pictures<'w, 's> {
    props: Query<
        'w,
        's,
        (&'static ExploreProp, Option<&'static Sprite>, &'static GlobalTransform, &'static InheritedVisibility),
    >,
    people: Query<'w, 's, (Entity, &'static GlobalTransform, &'static InheritedVisibility), With<ExploreNpc>>,
    ids: Query<'w, 's, &'static PersonId>,
    images: Option<Res<'w, Assets<Image>>>,
}

/// The id of a person in the scene, beside [`ExploreNpc`], which the scene
/// itself moves and so holds on to.
#[derive(Component)]
pub struct PersonId(pub String);

/// A thing without a picture is a small sign on a post.
const MARKER: Rect = Rect { min: Vec2::new(-26.0, -12.0), max: Vec2::new(26.0, 27.0) };
/// A person, from the feet up.
const PERSON: Rect = Rect { min: Vec2::new(-15.0, -6.0), max: Vec2::new(15.0, 46.0) };

impl Pictures<'_, '_> {
    /// Everything on show: its id, how far in front it stands, where its
    /// picture is, and the picture itself if it has one.
    fn all(&self) -> impl Iterator<Item = (&str, f32, Rect, Option<&Image>)> {
        let props = self.props.iter().filter(|(.., seen)| seen.get()).map(|(prop, sprite, place, _)| {
            let image = sprite.and_then(|s| self.images.as_ref()?.get(&s.image));
            let on = image.map_or(MARKER, |image| {
                Rect::from_center_size(Vec2::ZERO, image.size_f32() * place.scale().truncate())
            });
            let middle = place.translation();
            (prop.id.as_str(), middle.z, moved(on, middle.truncate()), image)
        });
        let people = self.people.iter().filter(|(.., seen)| seen.get()).filter_map(|(e, place, _)| {
            let feet = place.translation();
            Some((self.ids.get(e).ok()?.0.as_str(), feet.z, moved(PERSON, feet.truncate()), None))
        });
        props.chain(people)
    }

    /// Whose picture is at a spot: the one in front.
    pub fn at(&self, spot: Vec2) -> Option<&str> {
        self.all()
            .filter(|(_, _, on, image)| {
                on.contains(spot) && image.is_none_or(|image| painted(image, (spot - on.min) / on.size()))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, ..)| id)
    }

    /// A spot on somebody's or something's picture, where nobody stands before
    /// it if there is one.
    pub fn spot_on(&self, id: &str) -> Option<Vec2> {
        let (_, _, on, image) = self.all().find(|(other, ..)| *other == id)?;
        // The middle, or the next best: a table has air between its legs.
        let steps = [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8];
        let painted: Vec<Vec2> = steps
            .iter()
            .flat_map(|x| steps.iter().map(move |y| Vec2::new(*x, *y)))
            .filter(|part| image.is_none_or(|image| painted(image, *part)))
            .map(|part| on.min + part * on.size())
            .collect();
        painted.iter().find(|spot| self.at(**spot) == Some(id)).or(painted.first()).copied()
    }
}

fn moved(rect: Rect, by: Vec2) -> Rect {
    Rect { min: rect.min + by, max: rect.max + by }
}

/// Whether a picture has something at a spot (from 0 to 1, upwards) or close
/// beside it, and not only air.
fn painted(image: &Image, part: Vec2) -> bool {
    let size = image.size_f32();
    let pixel = Vec2::new(part.x, 1.0 - part.y) * size;
    let near = size.max_element() * 0.05;
    [(0.0, 0.0), (near, 0.0), (-near, 0.0), (0.0, near), (0.0, -near)].into_iter().any(|(x, y)| {
        let at = (pixel + Vec2::new(x, y)).clamp(Vec2::ZERO, size - 1.0);
        // A picture that only the graphics card still holds counts as full.
        image.get_color_at(at.x as u32, at.y as u32).map_or(true, |color| color.alpha() > 0.2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    /// A picture whose upper half is painted.
    fn upper_half(size: u32) -> Image {
        let data = (0..size * size).flat_map(|i| [255, 255, 255, if i < size * size / 2 { 255 } else { 0 }]);
        let extent = Extent3d { width: size, height: size, depth_or_array_layers: 1 };
        Image::new(extent, TextureDimension::D2, data.collect(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all())
    }

    /// Props at the same spot, one in front of the other, and a person to the right.
    #[test]
    fn a_spot_belongs_to_the_picture_in_front_and_not_to_the_air_around_it() {
        let mut app = App::new();
        let mut images = Assets::<Image>::default();
        let image = images.add(upper_half(100));
        app.insert_resource(images);
        let seen = InheritedVisibility::VISIBLE;
        for (id, z, y) in [("behind", 1.0, 0.0), ("front", 2.0, -30.0)] {
            app.world_mut().spawn((
                ExploreProp { id: id.into() },
                Sprite { image: image.clone(), ..default() },
                GlobalTransform::from_xyz(0.0, y, z),
                seen,
            ));
        }
        let pete = cc_core::explore::Npc { id: "pete".into(), ..ron::from_str("(id: \"\", name: \"Pete\", home: (x: 0, y: 0))").unwrap() };
        app.world_mut().spawn((
            ExploreNpc::new(&pete, 1),
            PersonId("pete".into()),
            GlobalTransform::from_xyz(200.0, 0.0, 1.0),
            seen,
        ));
        app.add_systems(Update, |pictures: Pictures| {
            assert_eq!(pictures.at(Vec2::new(0.0, 40.0)), Some("behind"));
            assert_eq!(pictures.at(Vec2::new(0.0, 10.0)), Some("front"), "both are there, one is in front");
            assert_eq!(pictures.at(Vec2::new(0.0, -20.0)), Some("front"));
            assert_eq!(pictures.at(Vec2::new(0.0, -60.0)), None, "the lower half of a picture is air");
            assert_eq!(pictures.at(Vec2::new(200.0, 30.0)), Some("pete"));
            for id in ["behind", "front", "pete"] {
                assert_eq!(pictures.at(pictures.spot_on(id).unwrap()), Some(id));
            }
        });
        app.update();
    }
}
