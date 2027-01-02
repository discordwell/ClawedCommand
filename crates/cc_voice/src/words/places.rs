//! Places a player would name, found on the ground itself: ponds and rivers,
//! ruins, woods, crossings, hills. A mission adds names of its own.

use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::terrain::TerrainType;

use super::field::{Side, center, dist2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    Pond,
    Lake,
    River,
    Ruins,
    Woods,
    Bridge,
    Ford,
    Hill,
    Ramp,
    /// Only the mission knows what it is.
    Named,
}

impl PlaceKind {
    pub fn word(self) -> &'static str {
        match self {
            PlaceKind::Pond => "pond",
            PlaceKind::Lake => "lake",
            PlaceKind::River => "river",
            PlaceKind::Ruins => "ruins",
            PlaceKind::Woods => "woods",
            PlaceKind::Bridge => "bridge",
            PlaceKind::Ford => "ford",
            PlaceKind::Hill => "hill",
            PlaceKind::Ramp => "ramp",
            PlaceKind::Named => "spot",
        }
    }

    pub fn is_water(self) -> bool {
        matches!(self, PlaceKind::Pond | PlaceKind::Lake | PlaceKind::River)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub kind: PlaceKind,
    /// As an answer says it: "the east pond".
    pub name: String,
    /// What the mission calls it, in lower case: "lily pond", "lily".
    pub called: Vec<String>,
    pub center: GridPos,
    pub tiles: Vec<GridPos>,
}

/// A name a mission gives to a spot.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedSpot {
    /// As a sentence says it: "the East Pond", "Lily Pond".
    pub name: String,
    pub also: Vec<String>,
    pub at: GridPos,
}

/// A river is at least this long, and this many times longer than wide.
const RIVER_LENGTH: i32 = 14;
const RIVER_SLIMNESS: i32 = 3;
const LAKE_TILES: usize = 90;
/// A ford or bridge has water on both sides within this many tiles.
const CROSSING_REACH: i32 = 7;
/// A named spot this near to a found place is that place.
const SAME_PLACE: i32 = 5;

/// Everything worth a name on `map`, the mission's own names first.
pub fn find_places(map: &GameMap, named: &[NamedSpot]) -> Vec<Place> {
    let terrain = |p: GridPos| map.get(p).map(|t| t.effective_terrain());
    let wet = |p| terrain(p).is_some_and(|t| t.is_water());
    let deep = |p| terrain(p) == Some(TerrainType::Water);
    let mut found: Vec<(PlaceKind, Vec<GridPos>)> = Vec::new();

    for tiles in patches(map, 1, wet) {
        if tiles.len() >= 4 && tiles.iter().any(|t| deep(*t)) {
            found.push((water_kind(&tiles), tiles));
        }
    }
    let rivers: Vec<GridPos> = found
        .iter()
        .filter(|(kind, _)| *kind != PlaceKind::Pond)
        .flat_map(|(_, tiles)| tiles.iter().copied())
        .collect();
    // A crossing is walkable ground with deep water on two opposite sides.
    let crossing = |p: GridPos| {
        let water_toward = |dx: i32, dy: i32| {
            (1..=CROSSING_REACH).any(|i| deep(GridPos::new(p.x + dx * i, p.y + dy * i)))
        };
        map.is_passable(p)
            && (water_toward(0, 1) && water_toward(0, -1)
                || water_toward(1, 0) && water_toward(-1, 0))
            && rivers.iter().any(|r| dist2(*r, p) <= 2)
    };
    for tiles in patches(map, 2, crossing) {
        if tiles.len() >= 3 {
            let paved = tiles.iter().any(|t| {
                matches!(terrain(*t), Some(TerrainType::Road | TerrainType::Boardwalk | TerrainType::Dirt))
            });
            found.push((if paved { PlaceKind::Bridge } else { PlaceKind::Ford }, tiles));
        }
    }
    for tiles in patches(map, 2, |p| terrain(p) == Some(TerrainType::TechRuins)) {
        found.push((PlaceKind::Ruins, tiles));
    }
    for tiles in patches(map, 1, |p| terrain(p) == Some(TerrainType::Forest)) {
        if tiles.len() >= 6 {
            found.push((PlaceKind::Woods, tiles));
        }
    }
    for tiles in patches(map, 2, |p| matches!(terrain(p), Some(TerrainType::Ramp | TerrainType::Steps))) {
        found.push((PlaceKind::Ramp, tiles));
    }
    let ground = map.tiles().iter().filter(|t| t.terrain.base_passable()).count();
    for tiles in patches(map, 1, |p| map.is_passable(p) && map.elevation_at(p) > 0) {
        if tiles.len() >= 6 && tiles.len() * 5 < ground * 2 {
            found.push((PlaceKind::Hill, tiles));
        }
    }

    let mut places: Vec<Place> = name_apart(found);
    for spot in named.iter().rev() {
        let called: Vec<String> = std::iter::once(&spot.name)
            .chain(&spot.also)
            .map(|n| n.trim_start_matches("the ").to_lowercase())
            .collect();
        let near = |p: &Place| p.tiles.iter().map(|t| dist2(*t, spot.at)).min().unwrap_or(i32::MAX);
        // "East Pond" belongs to the pond there, not to the woods beside it.
        let host = places
            .iter()
            .enumerate()
            .filter(|(_, p)| called.iter().any(|c| c.contains(p.kind.word())))
            .map(|(i, p)| (near(p), i))
            .filter(|(d, _)| *d <= SAME_PLACE * SAME_PLACE)
            .min();
        let mut place = match host {
            Some((_, i)) => places.remove(i),
            None => Place {
                kind: PlaceKind::Named,
                name: String::new(),
                called: Vec::new(),
                center: spot.at,
                tiles: vec![spot.at],
            },
        };
        place.name = spot.name.clone();
        // The mission knows better than the shape where the middle is.
        if map.is_passable(spot.at) {
            place.center = spot.at;
        }
        place.called = called;
        places.insert(0, place);
    }
    places
}

fn water_kind(tiles: &[GridPos]) -> PlaceKind {
    let span = |f: fn(&GridPos) -> i32| {
        let (lo, hi) = tiles.iter().map(f).fold((i32::MAX, i32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        hi - lo + 1
    };
    let (w, h) = (span(|t| t.x), span(|t| t.y));
    let long = w.max(h);
    // A winding river fills little of its box, so its width is its area over
    // its length.
    let wide = (tiles.len() as i32 / long.max(1)).max(1);
    if long >= RIVER_LENGTH && long >= wide * RIVER_SLIMNESS {
        PlaceKind::River
    } else if tiles.len() >= LAKE_TILES {
        PlaceKind::Lake
    } else {
        PlaceKind::Pond
    }
}

/// Connected patches of tiles that pass `test`; tiles up to `gap` apart
/// belong together.
fn patches(map: &GameMap, gap: i32, test: impl Fn(GridPos) -> bool) -> Vec<Vec<GridPos>> {
    let (w, h) = (map.width as i32, map.height as i32);
    let at = |x: i32, y: i32| (y * w + x) as usize;
    let mut open: Vec<bool> = (0..w * h).map(|i| test(GridPos::new(i % w, i / w))).collect();
    let mut out = Vec::new();
    for start in 0..w * h {
        if !open[start as usize] {
            continue;
        }
        open[start as usize] = false;
        let mut tiles = vec![GridPos::new(start % w, start / w)];
        let mut next = 0;
        while next < tiles.len() {
            let p = tiles[next];
            next += 1;
            for y in (p.y - gap).max(0)..=(p.y + gap).min(h - 1) {
                for x in (p.x - gap).max(0)..=(p.x + gap).min(w - 1) {
                    if open[at(x, y)] {
                        open[at(x, y)] = false;
                        tiles.push(GridPos::new(x, y));
                    }
                }
            }
        }
        out.push(tiles);
    }
    out
}

/// Name each patch: "the pond" when it is the only one, else by where it
/// lies among its own kind: "the north pond".
fn name_apart(found: Vec<(PlaceKind, Vec<GridPos>)>) -> Vec<Place> {
    let centers: Vec<(PlaceKind, GridPos)> = found
        .iter()
        .map(|(kind, tiles)| {
            let middle = center(tiles.iter().copied()).unwrap_or(tiles[0]);
            // The middle of a bent patch can lie outside it.
            let inside = tiles.iter().copied().min_by_key(|t| dist2(*t, middle));
            (*kind, inside.unwrap_or(middle))
        })
        .collect();
    found
        .into_iter()
        .zip(&centers)
        .map(|((kind, tiles), (_, middle))| {
            let kin: Vec<GridPos> =
                centers.iter().filter(|(k, _)| *k == kind).map(|(_, c)| *c).collect();
            let side = (kin.len() > 1)
                .then(|| center(kin.iter().copied()).and_then(|c| Side::of(c, *middle)))
                .flatten();
            let name = match side {
                Some(side) => format!("the {} {}", side.word(), kind.word()),
                None => format!("the {}", kind.word()),
            };
            Place { kind, name, called: Vec::new(), center: *middle, tiles }
        })
        .collect()
}
