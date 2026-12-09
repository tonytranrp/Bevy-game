//! The base landform: the valley cross-section around its axis (`floor(s) + a(z, side) * d^b`, soft-capped),
//! ridged mountains where the walls are high, the region-border envelope, landmark summits and small-scale
//! noise faded out near every constraint (river, lake, dam, pads, roads) so those stay exact.

use super::geom::{P2, Polyline, catmull_rom, lerp, polygon_sdf, rounded_rect_sdf, smoothstep};
use super::recipe::Recipe;
use crate::bake_noise::{DomainWarp, Ridged, unit};
use crate::noise::{Fbm, NoiseParams};

/// Piecewise-linear lookup in `(x, y)` pairs with increasing x (clamped at the ends).
pub fn piecewise(pairs: &[P2], x: f32) -> f32 {
    let Some(first) = pairs.first() else { return 0.0 };
    if x <= first[0] {
        return first[1];
    }
    for pair in pairs.windows(2) {
        if x <= pair[1][0] {
            let t = (x - pair[0][0]) / (pair[1][0] - pair[0][0]);
            return lerp(pair[0][1], pair[1][1], t);
        }
    }
    pairs.last().map_or(0.0, |last| last[1])
}

/// The polylines every stage queries.
pub struct Skeleton {
    pub axis: Polyline,
    pub river: Polyline,
    /// Bed height, width and floodplain at each river polyline point (bed non-increasing).
    pub bed: Vec<f32>,
    pub width: Vec<f32>,
    pub floodplain: Vec<f32>,
    pub roads: Vec<Polyline>,
}

impl Skeleton {
    pub fn new(recipe: &Recipe) -> Self {
        let axis = Polyline::new(&catmull_rom(&recipe.valley.axis, 6), 8.0, 0.0);
        let control: Vec<P2> = recipe.river.points.iter().map(|point| point.at).collect();
        let river = Polyline::new(&catmull_rom(&control, 12), 1.0, recipe.river.reach_m);
        // Arc length of each control point on the dense line (Catmull-Rom passes through them).
        let control_s: Vec<f32> = control.iter().map(|p| river.closest_brute(*p).s).collect();
        let along = |values: Vec<f32>| -> Vec<f32> {
            let pairs: Vec<P2> = control_s.iter().zip(values).map(|(s, v)| [*s, v]).collect();
            river.arc.iter().map(|s| piecewise(&pairs, *s)).collect()
        };
        let mut bed = along(recipe.river.points.iter().map(|p| p.bed_m).collect());
        for i in 1..bed.len() {
            bed[i] = bed[i].min(bed[i - 1]);
        }
        let width = along(recipe.river.points.iter().map(|p| p.width_m).collect());
        let floodplain = along(recipe.river.points.iter().map(|p| p.floodplain_m).collect());
        let roads = recipe
            .roads
            .iter()
            .map(|road| Polyline::new(&catmull_rom(&road.points, 10), 1.0, road.width_m * 0.5 + road.shoulder_m + 60.0))
            .collect();
        Self { axis, river, bed, width, floodplain, roads }
    }

    /// Bed, width and floodplain at river arc length `s`.
    pub fn river_at(&self, s: f32) -> (f32, f32, f32) {
        let i = self.river.arc.partition_point(|a| *a < s).min(self.bed.len().saturating_sub(1));
        (self.bed[i], self.width[i], self.floodplain[i])
    }
}

/// Noise fields shared (read-only) by all threads.
pub struct Fields {
    warp: DomainWarp,
    ridges: Ridged,
    hills: Fbm,
    detail: Fbm,
}

impl Fields {
    pub fn new(recipe: &Recipe) -> Self {
        let m = &recipe.mountains;
        let d = &recipe.detail;
        Self {
            warp: DomainWarp::new(NoiseParams::new(recipe.seed, m.warp_frequency).with_octaves(3), m.warp_m),
            ridges: Ridged::new(NoiseParams::new(recipe.seed.wrapping_add(1), m.frequency).with_octaves(m.octaves)),
            hills: Fbm::new(NoiseParams::new(recipe.seed.wrapping_add(2), d.hills_frequency).with_octaves(5)),
            detail: Fbm::new(NoiseParams::new(recipe.seed.wrapping_add(3), d.detail_frequency).with_octaves(4)),
        }
    }
}

/// Distance from `p` to the nearest constraint (river channel + floodplain edge, lake shore, dam, pads,
/// roads), capped at `cap`.
pub fn constraint_distance(recipe: &Recipe, skeleton: &Skeleton, p: P2, cap: f32) -> f32 {
    let mut best = cap;
    if let Some(c) = skeleton.river.closest(p) {
        let (_, width, floodplain) = skeleton.river_at(c.s);
        best = best.min((c.d - width * 0.5 - floodplain).max(0.0));
    }
    best = best.min(polygon_sdf(&recipe.lake.shore, p).abs());
    let (_, dam_d) = super::geom::segment_closest(recipe.dam.axis[0], recipe.dam.axis[1], p);
    best = best.min((dam_d - recipe.dam.face_downstream_m.max(recipe.dam.face_upstream_m)).max(0.0));
    for pad in &recipe.pads {
        best = best.min(rounded_rect_sdf(pad.at, pad.half_extents, pad.corner_m, p).max(0.0));
    }
    for (road, line) in recipe.roads.iter().zip(&skeleton.roads) {
        if let Some(c) = line.closest(p) {
            best = best.min((c.d - road.width_m * 0.5 - road.shoulder_m).max(0.0));
        }
    }
    best
}

/// The valley prior at `p`: `(floor + capped wall, distance to the axis, uncapped wall)`.
pub fn prior(recipe: &Recipe, skeleton: &Skeleton, p: P2) -> (f32, f32, f32) {
    let valley = &recipe.valley;
    let axis = skeleton.axis.closest_brute(p);
    let floor = piecewise(&valley.floor, axis.s);
    // side > 0 = left of the southward axis = west.
    let a = if axis.side > 0.0 { piecewise(&valley.west_a, p[1]) } else { piecewise(&valley.east_a, p[1]) };
    let raw_wall = a * axis.d.powf(valley.exponent);
    let wall = valley.wall_cap_m * (raw_wall / valley.wall_cap_m).tanh();
    (floor + wall, axis.d, raw_wall)
}

/// Separable box blur (3 passes ~ Gaussian) of a square field, radius in samples.
pub fn blur(samples: usize, field: &[f32], radius: usize) -> Vec<f32> {
    let mut a = field.to_vec();
    let mut b = vec![0.0f32; a.len()];
    let window = (2 * radius + 1) as f32;
    for _ in 0..3 {
        for horizontal in [true, false] {
            for line in 0..samples {
                let at = |k: usize| if horizontal { line * samples + k } else { k * samples + line };
                let clamp = |k: i64| k.clamp(0, samples as i64 - 1) as usize;
                let mut sum: f32 = (-(radius as i64)..=radius as i64).map(|k| a[at(clamp(k))]).sum();
                for k in 0..samples {
                    b[at(k)] = sum / window;
                    sum += a[at(clamp(k as i64 + radius as i64 + 1))] - a[at(clamp(k as i64 - radius as i64))];
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
    }
    a
}

/// The base height at `p` from its (blended) prior and uncapped wall: mountains, border envelope, summits,
/// masked noise (before water, dam, pads, roads and erosion).
pub fn base_height(recipe: &Recipe, skeleton: &Skeleton, fields: &Fields, p: P2, prior_m: f32, raw_wall: f32) -> f32 {
    let mut h = prior_m;
    let m = &recipe.mountains;
    let (wx, wz) = fields.warp.warp(p[0], p[1]);
    let mask = smoothstep(m.mask_m[0], m.mask_m[1], raw_wall);
    let ridges = m.amplitude_m * fields.ridges.sample01(wx, wz).powf(m.sharpness);
    h += mask * ridges;

    // Border envelope (N, E, W, and S outside the river outlet).
    let half = recipe.size_m * 0.5;
    let outlet = smoothstep(m.outlet_x[0] - 80.0, m.outlet_x[0], p[0])
        * (1.0 - smoothstep(m.outlet_x[1], m.outlet_x[1] + 80.0, p[0]));
    let edges = [p[1] + half, half - p[0], p[0] + half];
    let mut envelope = edges.iter().fold(0.0f32, |w, e| w.max(1.0 - smoothstep(0.0, m.border_band_m, *e)));
    envelope = envelope.max((1.0 - smoothstep(0.0, m.border_band_m, half - p[1])) * (1.0 - outlet));
    h = h.max(lerp(h, m.border_min_m + 0.5 * m.amplitude_m * fields.ridges.sample01(wz, wx), envelope));

    for summit in &recipe.summits {
        // Raise-only: a knoll on whatever is there, ridges kept on its flanks (no perfect cones, no bowls).
        let d = super::geom::dist(summit.at, p);
        let rise = smoothstep(summit.cap_m, summit.radius_m, d);
        let profile = summit.height_m - summit.drop_m * rise + 0.3 * ridges * rise;
        let weight = 1.0 - smoothstep(summit.radius_m, summit.radius_m * 1.5, d);
        h = lerp(h, h.max(profile), weight);
    }
    // Soft ceiling: heights above `ceiling_m[0]` compress toward `ceiling_m[0] + ceiling_m[1]`.
    let [knee, room] = m.ceiling_m;
    if h > knee && room > 0.0 {
        h = knee + room * ((h - knee) / room).tanh();
    }

    let d = &recipe.detail;
    let protect = smoothstep(0.0, d.protect_m, constraint_distance(recipe, skeleton, p, d.protect_m));
    let hills = unit(fields.hills.sample(wx, wz)) * 2.0 - 1.0;
    h += protect * (d.hills_m * hills * (1.0 - mask * 0.5) + d.detail_m * fields.detail.sample(p[0], p[1]));
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piecewise_clamps_and_interpolates() {
        let pairs = [[0.0, 10.0], [10.0, 20.0], [20.0, 0.0]];
        assert_eq!(piecewise(&pairs, -5.0), 10.0);
        assert_eq!(piecewise(&pairs, 5.0), 15.0);
        assert_eq!(piecewise(&pairs, 15.0), 10.0);
        assert_eq!(piecewise(&pairs, 50.0), 0.0);
    }
}
