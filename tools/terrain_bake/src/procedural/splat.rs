//! Splat maps for the 8-layer terrain material (slots fixed by `assets/config/terrain.ron`):
//! `splat_0.rgba` = grass, dirt, gravel, rock; `splat_1.rgba` = moss, sand, dry grass, scree; plus an RGBA grass
//! density mask for foliage (bevy_grass layout: R = density, G = blade height multiplier; B, A = 255). Simplified rules of the research note (s4.2) from slope, aspect, height, the
//! river, the lake and the roads. Every texel's 8 bytes sum to exactly 255 (largest remainder).

use super::field::{Shape, par_fill, slope_deg};
use super::geom::{polygon_sdf, smoothstep};
use super::recipe::Recipe;
use super::shape::Skeleton;

/// Layer slots.
pub const GRASS: usize = 0;
pub const DIRT: usize = 1;
pub const GRAVEL: usize = 2;
pub const ROCK: usize = 3;
pub const MOSS: usize = 4;
pub const SAND: usize = 5;
pub const DRY_GRASS: usize = 6;
pub const SCREE: usize = 7;

/// Raw layer weights at one sample (before normalising).
pub fn weights(recipe: &Recipe, skeleton: &Skeleton, p: [f32; 2], h: f32, slope: f32, north: f32) -> [f32; 8] {
    let mut w = [0.0f32; 8];
    w[ROCK] = smoothstep(38.0, 45.0, slope);
    w[SCREE] =
        smoothstep(28.0, 33.0, slope) * (1.0 - smoothstep(38.0, 42.0, slope)) * smoothstep(240.0, 300.0, h) * 0.8;
    w[GRASS] = (1.0 - smoothstep(22.0, 30.0, slope)) * (1.0 - smoothstep(300.0, 340.0, h));
    w[DIRT] = (smoothstep(15.0, 25.0, slope) - smoothstep(35.0, 40.0, slope)).max(0.0) * 0.6;
    // Aspect: `north` is the downhill direction's -z component (1 = faces north).
    w[MOSS] = smoothstep(0.3, 0.8, north) * smoothstep(5.0, 10.0, slope) * (1.0 - smoothstep(28.0, 32.0, slope)) * 0.6;
    w[DRY_GRASS] = smoothstep(0.3, 0.8, -north) * smoothstep(10.0, 14.0, slope) * smoothstep(140.0, 170.0, h) * 0.6;
    if let Some(c) = skeleton.river.closest(p) {
        let (bed, width, _) = skeleton.river_at(c.s);
        let above = h - (bed + recipe.river.depth_m * 0.5);
        if c.d < width * 0.5 + 6.0 && above < 1.5 && slope < 14.0 {
            w[GRAVEL] += 1.5;
        }
        if c.d < width * 0.5 + 10.0 && above < 0.6 && slope < 12.0 {
            w[SAND] += 0.8;
        }
    }
    let sdf = polygon_sdf(&recipe.lake.shore, p);
    if sdf < 20.0 && h > recipe.lake.fsl_m - 2.0 && h < recipe.lake.fsl_m + 1.5 {
        w[SAND] += 1.5;
    }
    for (road, line) in recipe.roads.iter().zip(&skeleton.roads) {
        if let Some(c) = line.closest(p) {
            let edge = road.width_m * 0.5;
            w[GRAVEL] += 3.0 * (1.0 - smoothstep(edge, edge + 1.0, c.d));
        }
    }
    w
}

/// Normalises to bytes summing to exactly 255 (largest remainder; all-zero -> grass).
pub fn to_bytes(w: &[f32; 8]) -> [u8; 8] {
    let total: f32 = w.iter().map(|v| v.max(0.0)).sum();
    if total <= 0.0 {
        let mut out = [0u8; 8];
        out[GRASS] = 255;
        return out;
    }
    let exact: Vec<f32> = w.iter().map(|v| v.max(0.0) / total * 255.0).collect();
    let mut out = [0u8; 8];
    let mut used = 0u32;
    for (slot, value) in out.iter_mut().zip(&exact) {
        *slot = value.floor() as u8;
        used += u32::from(*slot);
    }
    let mut order: Vec<usize> = (0..8).collect();
    order.sort_by(|a, b| (exact[*b] - exact[*b].floor()).total_cmp(&(exact[*a] - exact[*a].floor())).then(a.cmp(b)));
    for index in order.into_iter().take((255 - used) as usize) {
        out[index] += 1;
    }
    out
}

/// No grass this close to a pad's centre (teleport pads, the home base stations stand there); full density from
/// `PAD_CLEARING_M + PAD_CLEARING_EDGE_M`.
pub const PAD_CLEARING_M: f32 = 8.0;
pub const PAD_CLEARING_EDGE_M: f32 = 4.0;

/// Pure: grass density factor 0..1 at `p` from the pads' clearings.
pub fn pad_clearing(recipe: &Recipe, p: [f32; 2]) -> f32 {
    recipe.pads.iter().fold(1.0f32, |factor, pad| {
        let d = super::geom::dist(pad.at, p);
        factor.min(smoothstep(PAD_CLEARING_M, PAD_CLEARING_M + PAD_CLEARING_EDGE_M, d))
    })
}

/// The two RGBA8 splat images and the RGBA8 grass density, row-major like the heightmap.
pub struct Splat {
    pub splat_0: Vec<u8>,
    pub splat_1: Vec<u8>,
    pub grass_density: Vec<u8>,
}

/// Computes the splat maps over the final heights.
pub fn splat(shape: Shape, heights: &[f32], recipe: &Recipe, skeleton: &Skeleton) -> Splat {
    let n = shape.samples;
    let mut texels = vec![[0u8; 8]; n * n];
    par_fill(shape, &mut texels, |c, r, p| {
        let h = heights[r * n + c];
        let slope = slope_deg(shape, heights, c, r);
        let (r0, r1) = (r.saturating_sub(1), (r + 1).min(n - 1));
        // Downhill toward -z (north) when the height grows with z.
        let dz = heights[r1 * n + c] - heights[r0 * n + c];
        let north = (dz / ((r1 - r0).max(1) as f32 * shape.spacing())).clamp(-1.0, 1.0) * 4.0;
        to_bytes(&weights(recipe, skeleton, p, h, slope, north.clamp(-1.0, 1.0)))
    });
    let mut out =
        Splat { splat_0: vec![0; n * n * 4], splat_1: vec![0; n * n * 4], grass_density: vec![255; n * n * 4] };
    for (i, texel) in texels.iter().enumerate() {
        out.splat_0[i * 4..i * 4 + 4].copy_from_slice(&texel[0..4]);
        out.splat_1[i * 4..i * 4 + 4].copy_from_slice(&texel[4..8]);
        let lake = polygon_sdf(&recipe.lake.shore, shape.world(i % n, i / n)) < 0.0;
        let clearing = pad_clearing(recipe, shape.world(i % n, i / n));
        let density = f32::from(texel[GRASS].saturating_add(texel[DRY_GRASS] / 2)) * clearing;
        out.grass_density[i * 4] = if lake { 0 } else { density.round().clamp(0.0, 255.0) as u8 };
        // Dry grass is shorter: 0.6 height where it dominates.
        out.grass_density[i * 4 + 1] = 255 - (u16::from(texel[DRY_GRASS]) * 2 / 5).min(255) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_sum_to_255_and_steep_is_rock() {
        for w in [
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.3, 0.3, 0.3, 0.0, 0.1, 0.0, 0.0, 0.0],
            [0.0; 8],
            [1.0 / 3.0; 8],
        ] {
            let bytes = to_bytes(&w);
            assert_eq!(bytes.iter().map(|b| u32::from(*b)).sum::<u32>(), 255, "{w:?}");
        }
        let recipe = super::super::recipe::tests::small_recipe();
        let skeleton = Skeleton::new(&recipe);
        let steep = to_bytes(&weights(&recipe, &skeleton, [-100.0, 100.0], 120.0, 50.0, 0.0));
        assert!(steep[ROCK] > 200, "{steep:?}");
        let flat = to_bytes(&weights(&recipe, &skeleton, [-100.0, 100.0], 60.0, 2.0, 0.0));
        assert!(flat[GRASS] > 200, "{flat:?}");
    }

    #[test]
    fn pads_are_cleared_of_grass() {
        let recipe = crate::procedural::recipe::tests::small_recipe();
        let pad = recipe.pads.first().expect("a pad").at;
        assert!(pad_clearing(&recipe, pad) < 1e-6, "no grass on the pad centre");
        let far = [pad[0] + PAD_CLEARING_M + PAD_CLEARING_EDGE_M + 1.0, pad[1]];
        assert!((pad_clearing(&recipe, far) - 1.0).abs() < 1e-6);
    }
}
