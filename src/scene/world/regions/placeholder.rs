//! The PLACEHOLDER ground of a region whose heightmap is not baked yet (or cannot be used).
//!
//! Instead of a flat plane, the ground passes through the height of every piece of content the manifest
//! places (teleport points, energy sites, resource nodes, stations), blended between them by inverse distance
//! weighting. So pads, sites and nodes stand on it, the player arrives on solid ground and the gather range
//! rule (a 3D distance) still works. It is clearly not art: the procedural terrain material shows height and
//! slope bands, the root is named "Placeholder ground", and the player gets a notification.

use bevy::prelude::*;

use crate::sdk::terrain::heightmap::HeightmapError;
use crate::sdk::terrain::{Heightmap, HeightmapLayout};
use crate::sdk::world::RegionManifest;
use crate::utils::math::cast::u32_to_f32;

use crate::sdk::world::config::visuals::PlaceholderGroundTuning;

/// Below this squared distance (m^2) a grid sample takes the point's height exactly.
const SAME_SPOT_M2: f32 = 1e-6;

/// Every content position of the manifest (`[x, y, z]`, metres).
pub fn content_points(manifest: &RegionManifest) -> Vec<Vec3> {
    let points = manifest.teleport_points.iter().map(|point| point.position);
    let sites = manifest.energy_sites.iter().map(|site| site.position);
    let nodes = manifest.resource_nodes.iter().map(|node| node.position);
    let stations = manifest.stations.iter().map(|station| station.position);
    points.chain(sites).chain(nodes).chain(stations).map(Vec3::from_array).collect()
}

/// Pure: the height at `xz` blended from `points` (inverse distance weighting with `power`), clamped to
/// `[min, max]`. Without points: `min`.
pub fn blended_height(points: &[Vec3], xz: Vec2, power: f32, min: f32, max: f32) -> f32 {
    let mut weighted = 0.0;
    let mut total = 0.0;
    for point in points {
        let distance2 = point.xz().distance_squared(xz);
        if distance2 <= SAME_SPOT_M2 {
            return point.y.clamp(min, max);
        }
        let weight = distance2.powf(-0.5 * power);
        weighted += weight * point.y;
        total += weight;
    }
    if total > 0.0 && weighted.is_finite() { (weighted / total).clamp(min, max) } else { min }
}

/// Pure: the placeholder heightmap of `manifest` (region size and height range, `tuning.samples` per side).
pub fn placeholder_heightmap(
    manifest: &RegionManifest,
    tuning: PlaceholderGroundTuning,
) -> Result<Heightmap, HeightmapError> {
    let layout = HeightmapLayout {
        samples: tuning.samples,
        size_m: manifest.size_m,
        height_min_m: manifest.height_min_m,
        height_max_m: manifest.height_max_m,
    };
    layout.validate()?;
    let points = content_points(manifest);
    let spacing = manifest.size_m / u32_to_f32(tuning.samples.saturating_sub(1).max(1));
    let half = manifest.size_m * 0.5;
    let mut heights = Vec::with_capacity(layout.grid().sample_count());
    // Row = +Z, column = +X, centred (the terrain-local layout of `Heightmap`).
    for row in 0..tuning.samples {
        for col in 0..tuning.samples {
            let xz = Vec2::new(-half + u32_to_f32(col) * spacing, -half + u32_to_f32(row) * spacing);
            heights.push(blended_height(&points, xz, tuning.idw_power, manifest.height_min_m, manifest.height_max_m));
        }
    }
    Heightmap::new(layout, heights)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::logic::world::test_support::test_region;
    use crate::utils::testing::assert_exact_eq;

    fn tuning(samples: u32) -> PlaceholderGroundTuning {
        PlaceholderGroundTuning { samples, idw_power: 2.0 }
    }

    #[test]
    fn passes_through_content_and_spans_the_region() {
        let manifest = test_region();
        let map = placeholder_heightmap(&manifest, tuning(257)).expect("valid placeholder");
        let layout = map.layout();
        assert_eq!(layout.samples, 257);
        assert_exact_eq!(layout.size_m, manifest.size_m);
        let points = content_points(&manifest);
        assert_eq!(points.len(), 3 + 1 + 6 + 4, "pads, the site, nodes and stations");
        // Near each content point the surface is close to its height (the grid is 6 m; IDW is flat there).
        for point in &points {
            let height = map.height_at_local(point.xz()).expect("inside");
            assert!((height - point.y).abs() < 2.0, "{point}: ground {height}");
        }
    }

    #[test]
    fn no_points_and_bad_layouts() {
        assert_exact_eq!(blended_height(&[], Vec2::ZERO, 2.0, 5.0, 10.0), 5.0);
        let mut manifest = test_region();
        manifest.height_max_m = manifest.height_min_m;
        assert!(placeholder_heightmap(&manifest, tuning(257)).is_err(), "empty height range");
        assert!(placeholder_heightmap(&test_region(), tuning(1)).is_err(), "one sample");
    }

    proptest! {
        /// IDW is a convex blend: every height lies between the lowest and highest content height, and a sample
        /// exactly on a point takes its height.
        #[test]
        fn heights_stay_between_the_content_heights(
            raw in prop::collection::vec((-500.0f32..500.0, 0.0f32..400.0, -500.0f32..500.0), 1..12),
            x in -768.0f32..768.0,
            z in -768.0f32..768.0,
            power in 1.0f32..4.0,
        ) {
            let points: Vec<Vec3> = raw.iter().map(|(x, y, z)| Vec3::new(*x, *y, *z)).collect();
            let low = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let high = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let height = blended_height(&points, Vec2::new(x, z), power, 0.0, 450.0);
            prop_assert!(height >= low - 1e-3 && height <= high + 1e-3, "{height} outside {low}..{high}");
            let first = points[0];
            prop_assert!((blended_height(&points, first.xz(), power, 0.0, 450.0) - first.y).abs() < 1e-3);
        }
    }
}
