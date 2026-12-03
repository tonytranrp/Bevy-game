//! Chunk hierarchy and LOD maths.
//!
//! ```text
//! TerrainRoot (TerrainDesc, Transform, Collider)
//! └── TerrainChunk { coord }  x (n x n)   Transform = chunk origin (terrain-local)
//!     └── TerrainLod { level } x 4       Mesh3d + MeshMaterial3d + VisibilityRange
//! ```
//!
//! A chunk's origin is its centre in X/Z and the middle of its height range in Y. All four
//! LOD meshes are relative to it, so `VisibilityRange` (which measures from the entity origin)
//! hands the LODs over at the same camera distance and the dithered crossfade lines up.

use std::ops::Range;

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

use super::config::LOD_COUNT;
use super::heightmap::Heightmap;
use crate::utils::math::heightfield::ChunkLayout;

/// End distance of the coarsest LOD: far enough to mean "always" (finite for the GPU).
pub const FAR_DISTANCE_M: f32 = 1.0e7;

/// One chunk of a terrain (children: its LOD meshes).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct TerrainChunk {
    /// Chunk coordinates: x along +X, y along +Z.
    pub coord: UVec2,
}

/// One LOD mesh of a chunk (0 = finest).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainLod {
    pub level: u8,
}

/// Pure: the `VisibilityRange` of each LOD for hand-over distances `distances` (increasing)
/// and a crossfade `margin`. LOD 0 starts at 0, LOD 3 never ends; each LOD's end margin is
/// the next one's start margin (Bevy's crossfade rule).
pub fn lod_ranges(distances: [f32; LOD_COUNT - 1], margin: f32) -> [VisibilityRange; LOD_COUNT] {
    let margin = margin.max(0.0);
    let start = |level: usize| -> Range<f32> {
        match level {
            0 => 0.0..0.0,
            _ => distances[level - 1]..distances[level - 1] + margin,
        }
    };
    let end = |level: usize| -> Range<f32> {
        if level + 1 < LOD_COUNT {
            distances[level]..distances[level] + margin
        } else {
            FAR_DISTANCE_M..FAR_DISTANCE_M
        }
    };
    std::array::from_fn(|level| VisibilityRange { start_margin: start(level), end_margin: end(level), use_aabb: false })
}

/// Which LOD is fully visible at `distance` (ignoring crossfades): the first level whose
/// hand-over distance is beyond it.
pub fn lod_for_distance(distances: [f32; LOD_COUNT - 1], distance: f32) -> u8 {
    distances.iter().position(|&d| distance < d).unwrap_or(LOD_COUNT - 1) as u8
}

/// Pure: terrain-local origin of chunk `coord` (centre X/Z, mid height Y).
pub fn chunk_origin(map: &Heightmap, layout: ChunkLayout, coord: UVec2) -> Vec3 {
    let (c0, r0) = layout.chunk_first_sample(coord.x, coord.y);
    let half = layout.chunk_cells / 2;
    let centre = map.sample_position(c0 + half, r0 + half);
    let (low, high) = layout.chunk_bounds(map.heights(), coord.x, coord.y);
    Vec3::new(centre.x, (low + high) * 0.5, centre.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::terrain::heightmap::HeightmapLayout;

    #[test]
    fn lod_ranges_chain_and_cover_everything() {
        let ranges = lod_ranges([240.0, 480.0, 900.0], 24.0);
        assert_eq!(ranges[0].start_margin, 0.0..0.0);
        assert_eq!(ranges[0].end_margin, 240.0..264.0);
        for level in 0..LOD_COUNT - 1 {
            assert_eq!(ranges[level].end_margin, ranges[level + 1].start_margin, "crossfade pairs");
            assert!(ranges[level].start_margin.end <= ranges[level].end_margin.start);
        }
        assert_eq!(ranges[3].end_margin.start, FAR_DISTANCE_M);
        // Every distance is covered by at least one fully or partly visible LOD.
        for step in 0..2000 {
            let distance = step as f32 * 1.7;
            assert!(ranges.iter().any(|range| range.is_visible_at_all(distance)), "gap at {distance}");
        }
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 10.0), 0);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 300.0), 1);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 899.0), 2);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 5000.0), 3);
    }

    #[test]
    fn chunk_origins_are_centred() {
        let samples = 257;
        let heights: Vec<f32> = (0..samples * samples).map(|i| (i / samples) as f32).collect(); // h = row
        let map = Heightmap::new(HeightmapLayout { samples, size_m: 512.0, height_min_m: 0.0, height_max_m: 300.0 }, heights)
            .expect("valid");
        let layout = ChunkLayout::new(samples, 128).expect("layout");
        // spacing 2 m: chunk (0, 0) spans x, z in -256..0, rows 0..=128.
        assert_eq!(chunk_origin(&map, layout, UVec2::new(0, 0)), Vec3::new(-128.0, 64.0, -128.0));
        assert_eq!(chunk_origin(&map, layout, UVec2::new(1, 1)), Vec3::new(128.0, 192.0, 128.0));
    }
}
