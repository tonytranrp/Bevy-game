//! The deterministic TestRegion terrain: a meandering river valley running north-south
//! (along Z), ridged mountains on both flanks and a flat plateau (mesa) in the north-east.
//!
//! Heights are in metres, 0..450 (the u16 range of the output). The same seed always gives
//! bit-identical output: noise is fastnoise-lite (pure f32), rows are split across threads
//! but every sample is computed independently, so thread count does not change the result.

use std::f32::consts::TAU;

use crate::bake_noise::{DomainWarp, Ridged, unit};
use crate::heightfield::GridSpec;
use crate::noise::{Fbm, NoiseParams};
use crate::{BakeError, HeightGrid, HeightmapLayout, REGION_SAMPLES, REGION_SIZE_M};

/// Seed of the committed TestRegion recipe.
pub const TEST_SEED: i32 = 0x5E17;
/// Highest height representable in the TestRegion file (u16 65535).
pub const TEST_HEIGHT_MAX_M: f32 = 450.0;

/// The landform recipe (all distances in metres). The defaults are the TestRegion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recipe {
    pub seed: i32,
    /// River bed height at the south end (z = 0) and the north end (z = size).
    pub floor_south_m: f32,
    pub floor_north_m: f32,
    /// Distance from the river where the valley floor starts rising / reaches the mountains.
    pub valley_inner_m: f32,
    pub valley_outer_m: f32,
    /// River channel half width and depth.
    pub channel_half_width_m: f32,
    pub channel_depth_m: f32,
    /// Mountain base, ridge and hill amplitudes.
    pub mountain_base_m: f32,
    pub ridge_m: f32,
    pub hill_m: f32,
    /// Plateau centre (fractions of the size), flat radius, edge width and height.
    pub plateau_center: (f32, f32),
    pub plateau_radius_m: f32,
    pub plateau_edge_m: f32,
    pub plateau_height_m: f32,
    /// Fine surface detail amplitude.
    pub detail_m: f32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            seed: TEST_SEED,
            floor_south_m: 52.0,
            floor_north_m: 38.0,
            valley_inner_m: 60.0,
            valley_outer_m: 430.0,
            channel_half_width_m: 16.0,
            channel_depth_m: 5.0,
            mountain_base_m: 120.0,
            ridge_m: 240.0,
            hill_m: 70.0,
            plateau_center: (0.80, 0.24),
            plateau_radius_m: 210.0,
            plateau_edge_m: 110.0,
            plateau_height_m: 236.0,
            detail_m: 2.5,
        }
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

struct Fields {
    warp: DomainWarp,
    ridges: Ridged,
    hills: Fbm,
    detail: Fbm,
    river_wobble: Fbm,
    plateau_wobble: Fbm,
}

impl Fields {
    fn new(seed: i32) -> Self {
        Self {
            warp: DomainWarp::new(NoiseParams::new(seed, 1.0 / 700.0).with_octaves(3), 90.0),
            ridges: Ridged::new(NoiseParams::new(seed.wrapping_add(1), 1.0 / 520.0).with_octaves(5)),
            hills: Fbm::new(NoiseParams::new(seed.wrapping_add(2), 1.0 / 300.0).with_octaves(5)),
            detail: Fbm::new(NoiseParams::new(seed.wrapping_add(3), 1.0 / 40.0).with_octaves(4)),
            river_wobble: Fbm::new(NoiseParams::new(seed.wrapping_add(4), 1.0 / 450.0).with_octaves(3)),
            plateau_wobble: Fbm::new(NoiseParams::new(seed.wrapping_add(5), 1.0 / 160.0).with_octaves(3)),
        }
    }
}

impl Recipe {
    /// River centre X (metres) at `z` metres along a terrain of `size` metres.
    pub fn river_center_x(&self, fields_seed_wobble: f32, z: f32, size: f32) -> f32 {
        let v = z / size;
        size * (0.47 + 0.10 * (v * TAU * 1.15 + 0.6).sin() + 0.04 * (v * TAU * 2.7 + 2.0).sin())
            + 60.0 * fields_seed_wobble
    }

    fn height(&self, fields: &Fields, river_x: f32, x: f32, z: f32, size: f32) -> f32 {
        let v = z / size;
        let (wx, wz) = fields.warp.warp(x, z);
        let ridge = fields.ridges.sample01(wx, wz);
        let hill = unit(fields.hills.sample(wx, wz));
        let mountains = self.mountain_base_m + self.ridge_m * ridge.powf(1.6) + self.hill_m * hill;

        let to_river = (x - river_x).abs();
        let floor = lerp(self.floor_south_m, self.floor_north_m, v) + 6.0 * hill;
        let open = smoothstep(self.valley_inner_m, self.valley_outer_m, to_river).powf(1.3);
        let mut h = lerp(floor, mountains, open);
        h -= self.channel_depth_m * (1.0 - smoothstep(0.0, self.channel_half_width_m, to_river));

        let (pcx, pcz) = (self.plateau_center.0 * size, self.plateau_center.1 * size);
        let to_plateau = ((x - pcx).powi(2) + (z - pcz).powi(2)).sqrt() + 25.0 * fields.plateau_wobble.sample(x, z);
        let mesa = 1.0 - smoothstep(self.plateau_radius_m, self.plateau_radius_m + self.plateau_edge_m, to_plateau);
        let detail = fields.detail.sample(x, z);
        h = lerp(h, self.plateau_height_m + 0.6 * detail, mesa);
        h += self.detail_m * detail * (1.0 - 0.9 * mesa);
        h.clamp(1.0, TEST_HEIGHT_MAX_M - 1.0)
    }

    /// Heights of a `spec` grid (row-major, row = +Z), computed on all CPU threads.
    pub fn heights(&self, spec: GridSpec) -> Vec<f32> {
        let samples = spec.samples as usize;
        let spacing = spec.spacing();
        let size = spec.size_m;
        let mut heights = vec![0.0f32; spec.sample_count()];
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 32);
        let rows_per_thread = samples.div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            for (block, rows) in heights.chunks_mut(rows_per_thread * samples).enumerate() {
                scope.spawn(move || {
                    let fields = Fields::new(self.seed);
                    for (local_row, row) in rows.chunks_mut(samples).enumerate() {
                        let z = (block * rows_per_thread + local_row) as f32 * spacing;
                        let river_x = self.river_center_x(fields.river_wobble.sample(0.0, z), z, size);
                        for (col, out) in row.iter_mut().enumerate() {
                            *out = self.height(&fields, river_x, col as f32 * spacing, z, size);
                        }
                    }
                });
            }
        });
        heights
    }

    /// River centre X (metres) at row `z` for this recipe's seed (for checks and tools).
    pub fn river_x_at(&self, z: f32, size: f32) -> f32 {
        let fields = Fields::new(self.seed);
        self.river_center_x(fields.river_wobble.sample(0.0, z), z, size)
    }
}

/// The full-size TestRegion grid (1537 x 1537 samples, 1 m, 0..450 m).
pub fn test_region() -> Result<HeightGrid, BakeError> {
    test_grid(REGION_SAMPLES, REGION_SIZE_M, &Recipe::default())
}

/// A test-recipe grid of any size (smaller grids for fast checks).
pub fn test_grid(samples: u32, size_m: f32, recipe: &Recipe) -> Result<HeightGrid, BakeError> {
    let layout = HeightmapLayout { samples, size_m, height_min_m: 0.0, height_max_m: TEST_HEIGHT_MAX_M };
    layout.validate()?;
    HeightGrid::new(layout, recipe.heights(layout.spec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{encode_r16, files, write_terrain};

    #[test]
    fn same_seed_same_bytes_full_size() {
        let a = test_region().expect("grid");
        let b = test_region().expect("grid");
        assert_eq!(a.layout.samples, 1537);
        let (qa, qb) = (encode_r16(&a.quantize()), encode_r16(&b.quantize()));
        assert_eq!(qa.len(), 1537 * 1537 * 2);
        assert!(qa == qb, "two runs differ");
        let other = test_grid(129, 1536.0, &Recipe { seed: TEST_SEED + 1, ..Recipe::default() }).expect("grid");
        let same = test_grid(129, 1536.0, &Recipe::default()).expect("grid");
        assert_ne!(other.heights, same.heights, "another seed gives another terrain");
    }

    #[test]
    fn landforms_and_range() {
        let grid = test_region().expect("grid");
        let size = grid.layout.size_m;
        let samples = grid.layout.samples;
        let at = |x: f32, z: f32| grid.heights[(z.round() as u32 * samples + x.round() as u32) as usize];
        let (low, high) = grid.heights.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(low >= 1.0 && high <= TEST_HEIGHT_MAX_M - 1.0, "range {low}..{high}");
        assert!(high > 330.0, "ridges reach high ({high})");
        assert!(low < 50.0, "river is low ({low})");
        assert!(grid.quantize().iter().any(|&v| v > 45_000), "uses the upper u16 range");

        // River: low along its centreline, and the valley rises away from it.
        let recipe = Recipe::default();
        let mut river_sum = 0.0;
        for i in 0..64 {
            let z = 20.0 + i as f32 * 23.0;
            let x = recipe.river_x_at(z, size).clamp(0.0, size);
            let bed = at(x, z);
            river_sum += bed;
            let side = at((x + 420.0).min(size), z).max(at((x - 420.0).max(0.0), z));
            assert!(side > bed + 30.0, "valley walls rise at z {z}: bed {bed}, side {side}");
        }
        assert!(river_sum / 64.0 < 55.0, "mean river bed {}", river_sum / 64.0);

        // Plateau: flat (small spread) and raised.
        let (pcx, pcz) = (0.80 * size, 0.24 * size);
        let mut plateau = Vec::new();
        for dz in -12..=12 {
            for dx in -12..=12 {
                plateau.push(at(pcx + dx as f32 * 10.0, pcz + dz as f32 * 10.0));
            }
        }
        let mean = plateau.iter().sum::<f32>() / plateau.len() as f32;
        let spread = plateau.iter().fold(0.0f32, |m, &h| m.max((h - mean).abs()));
        assert!((mean - 236.0).abs() < 3.0, "plateau height {mean}");
        assert!(spread < 2.5, "plateau spread {spread}");
    }

    #[test]
    fn generated_files_are_consistent() {
        let dir = tempfile::tempdir().expect("temp dir");
        let grid = test_grid(257, 256.0, &Recipe::default()).expect("grid");
        let report = write_terrain(dir.path(), &grid).expect("written");
        assert_eq!(report.chunks, 4);
        let normal = image::open(dir.path().join(files::NORMAL)).expect("normal").to_rgb8();
        for pixel in normal.pixels() {
            let n: Vec<f32> = pixel.0.iter().map(|&c| c as f32 / 255.0 * 2.0 - 1.0).collect();
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((length - 1.0).abs() < 0.02, "unit normals ({length})");
            assert!(n[1] > 0.0, "normals point up");
        }
    }
}
