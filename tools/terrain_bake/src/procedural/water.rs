//! Water features, applied per sample on top of the base landform, in this order:
//!
//! 1. lake: inside the shore the ground drops from FSL - 0.5 m to FSL - depth over the shelf; just outside
//!    it is raised to at least FSL + freeboard (a closed shoreline, no leaks);
//! 2. dam: a rock bar across the valley on the dam axis, flat crest at `crest_m`, steep faces down to the
//!    gorge (south) and the lake (north), blending into the valley walls past the abutments;
//! 3. river: parabolic channel (bed .. bed + depth), flat floodplain at bed + depth, blended into the
//!    valley sides. The bed is non-increasing downstream by construction ([`Skeleton::new`]).

use super::geom::{P2, lerp, polygon_sdf, segment_closest, smoothstep};
use super::recipe::Recipe;
use super::shape::Skeleton;

/// Lake shaping at `p` (`h` = current height).
pub fn lake(recipe: &Recipe, p: P2, h: f32) -> f32 {
    let lake = &recipe.lake;
    let sdf = polygon_sdf(&lake.shore, p);
    if sdf < 0.0 {
        let bed = lake.fsl_m - 0.5 - (lake.depth_m - 0.5) * smoothstep(0.0, lake.shelf_m, -sdf);
        h.min(bed)
    } else {
        // Outside: a ring at least FSL + freeboard, rising 0.3 m per m, fading out by 60 m.
        let ring = lake.fsl_m + lake.freeboard_m + 0.3 * sdf;
        let weight = 1.0 - smoothstep(30.0, 60.0, sdf);
        h.max(lerp(h, ring, weight))
    }
}

/// Final guard after roads and pads: ground within `GUARD_M` outside the shore is kept at least
/// FSL + freeboard (a road cut must not open the lake); nothing else changes.
pub fn shore_guard(recipe: &Recipe, p: P2, h: f32) -> f32 {
    let sdf = polygon_sdf(&recipe.lake.shore, p);
    if (0.0..GUARD_M).contains(&sdf) { h.max(recipe.lake.fsl_m + recipe.lake.freeboard_m) } else { h }
}

const GUARD_M: f32 = 4.0;

/// The dam bar's height at `p`, and how strongly it applies (0..1).
pub fn dam_bar(recipe: &Recipe, p: P2, gorge_bed_m: f32, lake_bed_m: f32) -> (f32, f32) {
    let dam = &recipe.dam;
    let [a, b] = dam.axis;
    let length = super::geom::dist(a, b);
    let (dx, dz) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
    // Signed distance across the axis, > 0 downstream (south when a is the west abutment).
    let across = (p[0] - a[0]) * -dz + (p[1] - a[1]) * dx;
    let along = (p[0] - a[0]) * dx + (p[1] - a[1]) * dz;
    let beyond = (-along).max(along - length).max(0.0);
    let half = dam.crest_width_m * 0.5;
    let off = (across.abs() - half).max(0.0);
    let height = if across >= 0.0 {
        dam.crest_m - (dam.crest_m - gorge_bed_m) * (off / dam.face_downstream_m).min(1.0)
    } else {
        dam.crest_m - (dam.crest_m - lake_bed_m) * (off / dam.face_upstream_m).min(1.0)
    };
    // Abutments: the bar rises 5 m within 15 m past each end, then fades into the walls.
    let height = height + 5.0 * smoothstep(0.0, 15.0, beyond);
    let face = if across >= 0.0 { dam.face_downstream_m } else { dam.face_upstream_m };
    let weight = (1.0 - smoothstep(face, face + 20.0, across.abs()))
        * (1.0 - smoothstep(dam.abutment_m * 0.5, dam.abutment_m, beyond));
    (height, weight)
}

/// Dam shaping at `p`: the bar replaces the terrain inside its footprint (both raising and lowering, so
/// the gorge face is clean) and only raises it at the abutments.
pub fn dam(recipe: &Recipe, skeleton: &Skeleton, p: P2, h: f32) -> f32 {
    let gorge_bed = skeleton.bed.first().copied().unwrap_or(recipe.lake.fsl_m);
    let lake_bed = recipe.lake.fsl_m - recipe.lake.depth_m;
    let (bar, weight) = dam_bar(recipe, p, gorge_bed, lake_bed);
    if weight <= 0.0 {
        return h;
    }
    let (_, axis_d) = segment_closest(recipe.dam.axis[0], recipe.dam.axis[1], p);
    let footprint = axis_d <= recipe.dam.face_downstream_m.max(recipe.dam.face_upstream_m);
    let shaped = if footprint { bar } else { h.max(bar) };
    lerp(h, shaped, weight)
}

/// River shaping at `p`. `channel_only` re-carves just the channel (after erosion).
pub fn river(recipe: &Recipe, skeleton: &Skeleton, p: P2, h: f32, channel_only: bool) -> f32 {
    let Some(c) = skeleton.river.closest(p) else { return h };
    let (bed, width, floodplain) = skeleton.river_at(c.s);
    let half = width * 0.5;
    let depth = recipe.river.depth_m;
    // The plunge pool at the dam foot keeps the gorge face: no floodplain blending upstream of s = 0.
    if c.d < half {
        let channel = bed + depth * (c.d / half).powi(2);
        return h.min(channel);
    }
    if channel_only {
        return h;
    }
    let plain = bed + depth;
    let edge = half + floodplain;
    if c.d < edge {
        return plain;
    }
    let weight = smoothstep(edge, edge + recipe.river.blend_m, c.d);
    // Walls above the floodplain keep their height (blend toward them); ground below is raised to it.
    lerp(plain, h.max(plain), weight)
}

#[cfg(test)]
mod tests {
    use super::super::recipe::tests::small_recipe;
    use super::*;

    #[test]
    fn lake_bed_is_below_fsl_and_shore_ring_above() {
        let recipe = small_recipe();
        let centre = [0.0, -30.0];
        assert!(lake(&recipe, centre, 500.0) < recipe.lake.fsl_m - 1.0);
        // Just outside the shore polygon (north edge at z = -50).
        let outside = lake(&recipe, [0.0, -55.0], 0.0);
        assert!(outside >= recipe.lake.fsl_m + recipe.lake.freeboard_m - 1e-3, "{outside}");
    }

    #[test]
    fn dam_crest_is_flat_and_faces_drop() {
        let recipe = small_recipe();
        let (crest, weight) = dam_bar(&recipe, [0.0, -10.0], 60.0, 70.0);
        assert!((crest - recipe.dam.crest_m).abs() < 1e-3 && weight > 0.99);
        let (south, _) = dam_bar(&recipe, [0.0, -10.0 + recipe.dam.crest_width_m * 0.5 + 5.0], 60.0, 70.0);
        let (north, _) = dam_bar(&recipe, [0.0, -10.0 - recipe.dam.crest_width_m * 0.5 - 5.0], 60.0, 70.0);
        assert!(south < crest && north < crest, "{south} {north}");
    }
}

/// The region's water surfaces for the game (`assets/Regions/<Region>/water.ron`, read by `sdk::water`):
/// the reservoir at its FSL and the river as a centreline with surface height and width.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct WaterData {
    pub version: u32,
    pub lakes: Vec<LakeData>,
    pub rivers: Vec<RiverData>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LakeData {
    pub id: String,
    pub level_m: f32,
    pub shore: Vec<P2>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct RiverData {
    pub id: String,
    /// `(x, z, surface height, width)`, upstream first, about every `step` metres.
    pub points: Vec<[f32; 4]>,
}

/// Water surfaces of a recipe: the river surface sits `surface_fraction` of the bankfull depth above the bed.
pub fn water_data(recipe: &Recipe, skeleton: &Skeleton, step_m: f32, surface_fraction: f32) -> WaterData {
    let river = &skeleton.river;
    let mut points = Vec::new();
    let mut s = 0.0f32;
    while s <= river.length() {
        let p = river.at(s);
        let (bed, width, _) = skeleton.river_at(s);
        points.push([p[0], p[1], bed + recipe.river.depth_m * surface_fraction, width]);
        s += step_m;
    }
    WaterData {
        version: 1,
        lakes: vec![LakeData {
            id: "reservoir".to_owned(),
            level_m: recipe.lake.fsl_m,
            shore: recipe.lake.shore.clone(),
        }],
        rivers: vec![RiverData { id: "river".to_owned(), points }],
    }
}
