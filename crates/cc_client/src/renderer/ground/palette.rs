//! One table of ground colours, read by the ground shader and the minimap.

use bevy::prelude::*;

use cc_core::terrain::TerrainType;

/// How one kind of ground looks.
#[derive(Clone, Copy)]
pub struct Look {
    /// Main colour, sRGB.
    pub base: [u8; 3],
    /// Colour of the broad patches that break up large areas.
    pub patch: [u8; 3],
    /// Which kind lies over which where two natural kinds meet; the higher one
    /// is on top.
    pub layer: u8,
}

/// Muted, close in brightness, so that units and buildings are what stands out.
pub fn look(kind: TerrainType) -> Look {
    let (base, patch, layer) = match kind {
        TerrainType::Water => ([58, 104, 128], [50, 94, 120], 0),
        TerrainType::Shallows => ([112, 158, 163], [126, 170, 170], 1),
        TerrainType::Sand => ([205, 189, 150], [214, 200, 164], 2),
        TerrainType::Dirt => ([164, 143, 112], [173, 153, 122], 3),
        TerrainType::Road => ([188, 172, 140], [180, 163, 131], 4),
        TerrainType::Ramp => ([178, 165, 130], [170, 158, 122], 5),
        TerrainType::Grass => ([128, 151, 103], [138, 160, 110], 6),
        TerrainType::Forest => ([97, 125, 90], [90, 117, 86], 7),
        TerrainType::TechRuins => ([146, 151, 156], [138, 143, 150], 8),
        TerrainType::Rock => ([142, 143, 150], [130, 131, 140], 9),
        TerrainType::Concrete => ([172, 169, 164], [167, 164, 159], 10),
        TerrainType::Linoleum => ([192, 184, 165], [187, 178, 159], 10),
        TerrainType::CarpetTile => ([108, 116, 135], [104, 112, 131], 10),
        TerrainType::MetalGrate => ([104, 110, 116], [99, 105, 111], 10),
        TerrainType::DryWall => ([226, 221, 211], [223, 218, 208], 10),
        TerrainType::Sidewalk => ([184, 180, 172], [179, 175, 167], 10),
        TerrainType::Boardwalk => ([150, 119, 86], [143, 112, 80], 10),
        TerrainType::Asphalt => ([80, 84, 92], [76, 80, 88], 10),
        TerrainType::Steps => ([174, 170, 161], [168, 164, 155], 10),
        TerrainType::Facade => ([116, 107, 112], [111, 102, 108], 10),
    };
    Look { base, patch, layer }
}

pub fn linear([r, g, b]: [u8; 3]) -> Vec3 {
    let c = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_kind_of_ground_has_its_own_colour() {
        let colours: HashSet<_> = TerrainType::ALL.iter().map(|k| look(*k).base).collect();
        assert_eq!(colours.len(), TerrainType::ALL.len());
    }
}
