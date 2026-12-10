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

use super::config::{LOD_COUNT, ScreenErrorTuning};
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
    // Level `l` starts at hand-over `l - 1` (none for LOD 0) and ends at hand-over `l` (none
    // for the coarsest LOD).
    let start = |level: usize| -> Range<f32> {
        match level.checked_sub(1).and_then(|previous| distances.get(previous)) {
            Some(&distance) => distance..distance + margin,
            None => 0.0..0.0,
        }
    };
    let end = |level: usize| -> Range<f32> {
        match distances.get(level) {
            Some(&distance) => distance..distance + margin,
            None => FAR_DISTANCE_M..FAR_DISTANCE_M,
        }
    };
    std::array::from_fn(|level| VisibilityRange { start_margin: start(level), end_margin: end(level), use_aabb: false })
}

/// Pure: one chunk's hand-over distances from its LOD errors (`errors[l]` = error of LOD `l + 1`, m): each
/// LOD shows from where its error projects within the target, measured to the chunk's nearest point
/// (`half_diagonal_m` added, distances are to the chunk centre), never before `min_distance_m` and always at
/// least `margin + 1` m after the previous hand-over (the crossfade rule needs increasing distances).
pub fn chunk_lod_distances(
    errors: [f32; LOD_COUNT - 1],
    target: &ScreenErrorTuning,
    margin: f32,
    half_diagonal_m: f32,
) -> [f32; LOD_COUNT - 1] {
    let mut previous = 0.0f32;
    errors.map(|error| {
        let wanted = target.distance_for_error(error.max(0.0)) + half_diagonal_m;
        let distance =
            wanted.max(target.min_distance_m).max(previous + margin.max(0.0) + 1.0).min(FAR_DISTANCE_M * 0.5);
        previous = distance;
        distance
    })
}

/// Which LOD is fully visible at `distance` (ignoring crossfades): the first level whose
/// hand-over distance is beyond it.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "terrain toolkit API (CLAUDE.md, Terrain and sky): for region loading, foliage and gameplay"
    )
)]
pub fn lod_for_distance(distances: [f32; LOD_COUNT - 1], distance: f32) -> u8 {
    let level = distances.iter().position(|&d| distance < d).unwrap_or(LOD_COUNT - 1);
    // LOD_COUNT is 4, so the level always fits.
    u8::try_from(level).unwrap_or(u8::MAX)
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
    use crate::utils::math::cast::u32_to_f32;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn lod_ranges_chain_and_cover_everything() {
        let ranges = lod_ranges([240.0, 480.0, 900.0], 24.0);
        assert_eq!(ranges[0].start_margin, 0.0..0.0);
        assert_eq!(ranges[0].end_margin, 240.0..264.0);
        for level in 0..LOD_COUNT - 1 {
            assert_eq!(ranges[level].end_margin, ranges[level + 1].start_margin, "crossfade pairs");
            assert!(ranges[level].start_margin.end <= ranges[level].end_margin.start);
        }
        assert_exact_eq!(ranges[3].end_margin.start, FAR_DISTANCE_M);
        // Every distance is covered by at least one fully or partly visible LOD.
        for step in 0..2000u16 {
            let distance = f32::from(step) * 1.7;
            assert!(ranges.iter().any(|range| range.is_visible_at_all(distance)), "gap at {distance}");
        }
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 10.0), 0);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 300.0), 1);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 899.0), 2);
        assert_eq!(lod_for_distance([240.0, 480.0, 900.0], 5000.0), 3);
    }

    /// Regression (indexing removed): every level gets its own hand-overs, the first starts at 0,
    /// the last never ends, and a NaN distance picks the coarsest LOD.
    #[test]
    fn lod_ranges_cover_every_level() {
        let distances = [100.0, 200.0, 300.0];
        let ranges = lod_ranges(distances, -5.0);
        assert_exact_eq!(ranges[0].start_margin, 0.0..0.0);
        for level in 1..LOD_COUNT {
            assert_exact_eq!(
                ranges[level].start_margin,
                distances[level - 1]..distances[level - 1],
                "negative margin clamps to 0"
            );
        }
        assert_exact_eq!(ranges[LOD_COUNT - 1].end_margin, FAR_DISTANCE_M..FAR_DISTANCE_M);
        assert_eq!(usize::from(lod_for_distance(distances, f32::NAN)), LOD_COUNT - 1);
        assert_eq!(lod_for_distance(distances, -1.0), 0);
    }

    #[test]
    fn per_chunk_distances_follow_the_error() {
        let target = ScreenErrorTuning {
            max_error_px: 1.0,
            screen_height_px: 1440.0,
            vfov_deg: 60.0,
            min_distance_m: 100.0,
            error_quantile: 1.0,
        };
        // 1 px at 1 m = 2 tan(30 deg) / 1440 = 0.802 mm: 0.19 m of error is fine from ~237 m (+ the half diagonal).
        let rough = chunk_lod_distances([0.19, 0.38, 0.72], &target, 0.0, 90.5);
        assert!((rough[0] - (0.19 / 0.000_801_875 + 90.5)).abs() < 1.0, "{rough:?}");
        assert!(rough[0] < rough[1] && rough[1] < rough[2]);
        let flat = chunk_lod_distances([0.0, 0.0, 0.01], &target, 0.0, 90.5);
        assert_exact_eq!(flat[0], 100.0);
        assert_exact_eq!(flat[1], 101.0);
        assert!(flat[2] > flat[1]);
    }

    #[test]
    fn chunk_origins_are_centred() {
        let samples = 257;
        let heights: Vec<f32> = (0..samples * samples).map(|i| u32_to_f32(i / samples)).collect(); // h = row
        let map =
            Heightmap::new(HeightmapLayout { samples, size_m: 512.0, height_min_m: 0.0, height_max_m: 300.0 }, heights)
                .expect("valid");
        let layout = ChunkLayout::new(samples, 128).expect("layout");
        // spacing 2 m: chunk (0, 0) spans x, z in -256..0, rows 0..=128.
        assert_eq!(chunk_origin(&map, layout, UVec2::new(0, 0)), Vec3::new(-128.0, 64.0, -128.0));
        assert_eq!(chunk_origin(&map, layout, UVec2::new(1, 1)), Vec3::new(128.0, 192.0, 128.0));
    }
}
