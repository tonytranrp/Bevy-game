//! The generator's report (printed and written to `terrain/source/bake_report.ron`) and its hard limits:
//! flat pads, a river bed that never rises downstream, graded roads, a closed lake shore, the range used,
//! walkability from the entry pad to every manifest target, and the height the terrain gives each target.

use std::collections::VecDeque;

use serde::Serialize;

use super::constraints::RoadProfile;
use super::field::{Shape, sample, slope_deg};
use super::geom::{polygon_sdf, rounded_rect_sdf};
use super::manifest::Target;
use super::recipe::Recipe;
use super::shape::Skeleton;

/// One pad's flatness.
#[derive(Debug, Clone, Serialize)]
pub struct PadCheck {
    pub name: String,
    pub max_slope_deg: f32,
    pub max_error_m: f32,
}

/// One road's grading.
#[derive(Debug, Clone, Serialize)]
pub struct RoadCheck {
    pub name: String,
    pub length_m: f32,
    pub max_grade: f32,
    pub deficit_m: f32,
}

/// One manifest position.
#[derive(Debug, Clone, Serialize)]
pub struct TargetCheck {
    pub id: String,
    pub manifest_y: f32,
    pub terrain_y: f32,
    pub reachable: bool,
}

/// Everything the generator measured.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub fnv1a64: String,
    pub height_min_m: f32,
    pub height_max_m: f32,
    pub clamped_cells: usize,
    /// Share of cells per 5-degree slope bin (0-5, 5-10, ...), percent.
    pub slope_histogram_pct: Vec<f32>,
    pub slope_over_45_pct: f32,
    pub pads: Vec<PadCheck>,
    /// Places where the terrain under the river centreline rises downstream by more than 1 LSB.
    pub river_rises: usize,
    pub river_max_rise_m: f32,
    pub roads: Vec<RoadCheck>,
    /// Ground cells within 3 m outside the lake shore that sit below the FSL.
    pub lake_leaks: usize,
    /// Steepest ground (deg) 3-40 m outside the lake shore (the first metres are the 1.5 m waterline lip), more than `abutment + 50` m from the dam axis
    /// (its faces and abutments are walls on purpose).
    pub lake_bank_max_deg: f32,
    pub erosion: Vec<(f64, f64, f32, f32)>,
    pub walkable_km2: f32,
    pub targets: Vec<TargetCheck>,
    pub seconds: f32,
}

impl Report {
    /// The hard limits; returns every broken one.
    pub fn failures(&self) -> Vec<String> {
        let mut out = Vec::new();
        for pad in &self.pads {
            if pad.max_slope_deg > 3.0 || pad.max_error_m > 0.05 {
                out.push(format!(
                    "pad {}: slope {:.1} deg, error {:.3} m",
                    pad.name, pad.max_slope_deg, pad.max_error_m
                ));
            }
        }
        if self.river_rises > 0 {
            out.push(format!(
                "river bed rises downstream at {} places (max {:.3} m)",
                self.river_rises, self.river_max_rise_m
            ));
        }
        if self.lake_bank_max_deg > 40.0 {
            out.push(format!("lake bank {:.1} deg steeper than the 40 deg route limit", self.lake_bank_max_deg));
        }
        if self.lake_leaks > 0 {
            out.push(format!("{} shore cells below the lake level", self.lake_leaks));
        }
        if self.clamped_cells > 0 {
            out.push(format!("{} cells clamped to the height range", self.clamped_cells));
        }
        for target in self.targets.iter().filter(|target| !target.reachable) {
            out.push(format!("{} is not reachable on foot from the entry pad", target.id));
        }
        out
    }
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Cells reachable on foot from `start` (8-neighbour steps no steeper than `max_deg`, never into the lake).
pub fn walkable_from(shape: Shape, heights: &[f32], recipe: &Recipe, start: (usize, usize), max_deg: f32) -> Vec<bool> {
    let n = shape.samples;
    let limit = max_deg.to_radians().tan();
    // A cell steeper than the route limit cannot be stood on (no walking along cliffs by contour steps).
    let mut steep = vec![false; n * n];
    super::field::par_fill(shape, &mut steep, |c, r, _| slope_deg(shape, heights, c, r) > max_deg);
    let mut lake = vec![false; n * n];
    super::field::par_fill(shape, &mut lake, |_, _, p| polygon_sdf(&recipe.lake.shore, p) < 0.0);
    let mut seen = vec![false; n * n];
    let mut queue = VecDeque::new();
    let first = start.1 * n + start.0;
    seen[first] = true;
    queue.push_back(first);
    while let Some(i) = queue.pop_front() {
        let (c, r) = ((i % n) as i64, (i / n) as i64);
        for (dc, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (nc, nr) = (c + dc, r + dr);
            if nc < 0 || nr < 0 || nc as usize >= n || nr as usize >= n {
                continue;
            }
            let j = nr as usize * n + nc as usize;
            if seen[j] || lake[j] || steep[j] {
                continue;
            }
            let run = if dc != 0 && dr != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * shape.spacing();
            if (heights[j] - heights[i]).abs() / run <= limit {
                seen[j] = true;
                queue.push_back(j);
            }
        }
    }
    seen
}

/// Measures everything (heights = the dequantised final grid).
#[expect(clippy::too_many_arguments, reason = "one call site; the inputs are the generator's stage outputs")]
pub fn measure(
    shape: Shape,
    heights: &[f32],
    quantised_bytes: &[u8],
    recipe: &Recipe,
    skeleton: &Skeleton,
    profiles: &[RoadProfile],
    targets: &[Target],
    clamped: usize,
) -> Report {
    let n = shape.samples;
    let mut report =
        Report { fnv1a64: format!("{:016x}", fnv1a64(quantised_bytes)), clamped_cells: clamped, ..Report::default() };
    report.height_min_m = heights.iter().copied().fold(f32::MAX, f32::min);
    report.height_max_m = heights.iter().copied().fold(f32::MIN, f32::max);

    let mut slopes = vec![0.0f32; n * n];
    super::field::par_fill(shape, &mut slopes, |c, r, _| slope_deg(shape, heights, c, r));
    let mut bins = [0usize; 18];
    for slope in &slopes {
        bins[((*slope / 5.0) as usize).min(17)] += 1;
    }
    let total = slopes.len() as f32;
    report.slope_histogram_pct = bins.iter().map(|count| *count as f32 * 100.0 / total).collect();
    report.slope_over_45_pct = slopes.iter().filter(|s| **s > 45.0).count() as f32 * 100.0 / total;

    for pad in &recipe.pads {
        let (mut max_slope, mut max_error) = (0.0f32, 0.0f32);
        let reach = pad.half_extents[0].max(pad.half_extents[1]);
        let (c0, r0) = shape.cell([pad.at[0] - reach, pad.at[1] - reach]);
        let (c1, r1) = shape.cell([pad.at[0] + reach, pad.at[1] + reach]);
        for r in r0..=r1 {
            for c in c0..=c1 {
                // Whole cells inside the flat area (1 m margin: the slope stencil reaches the neighbours).
                if rounded_rect_sdf(pad.at, pad.half_extents, pad.corner_m, shape.world(c, r)) <= -1.0 {
                    max_slope = max_slope.max(slopes[r * n + c]);
                    max_error = max_error.max((heights[r * n + c] - pad.height_m).abs());
                }
            }
        }
        report.pads.push(PadCheck { name: pad.name.clone(), max_slope_deg: max_slope, max_error_m: max_error });
    }

    let lsb = (recipe.height_max_m - recipe.height_min_m) / 65535.0;
    let bed: Vec<f32> = skeleton.river.points.iter().map(|p| sample(shape, heights, *p)).collect();
    let mut lowest = f32::MAX;
    for (index, h) in bed.iter().enumerate() {
        let inside = shape.cell(skeleton.river.points[index]);
        let on_map = skeleton.river.points[index].iter().all(|v| v.abs() < recipe.size_m * 0.5 - 1.0);
        if !on_map || inside.0 == 0 {
            continue;
        }
        if *h > lowest + lsb * 1.5 {
            report.river_rises += 1;
            report.river_max_rise_m = report.river_max_rise_m.max(h - lowest);
        }
        lowest = lowest.min(*h);
    }

    for (road, profile) in recipe.roads.iter().zip(profiles) {
        report.roads.push(RoadCheck {
            name: road.name.clone(),
            length_m: profile.length_m,
            max_grade: profile.max_grade,
            deficit_m: profile.deficit_m,
        });
    }

    let mut leaks = vec![false; n * n];
    super::field::par_fill(shape, &mut leaks, |c, r, p| {
        let sdf = polygon_sdf(&recipe.lake.shore, p);
        sdf > 0.0 && sdf < 3.0 && heights[r * n + c] < recipe.lake.fsl_m
    });
    report.lake_leaks = leaks.iter().filter(|leak| **leak).count();
    let [dam_a, dam_b] = recipe.dam.axis;
    let mut bank = vec![0.0f32; n * n];
    super::field::par_fill(shape, &mut bank, |c, r, p| {
        let sdf = polygon_sdf(&recipe.lake.shore, p);
        let near_dam = super::geom::segment_closest(dam_a, dam_b, p).1 < recipe.dam.abutment_m + 50.0;
        if sdf > 3.0 && sdf < 40.0 && !near_dam { super::field::slope_deg(shape, heights, c, r) } else { 0.0 }
    });
    report.lake_bank_max_deg = bank.iter().copied().fold(0.0, f32::max);

    let entry = recipe.pads.first().map_or([0.0, 0.0], |pad| pad.at);
    let walkable = walkable_from(shape, heights, recipe, shape.cell(entry), recipe.route_max_deg);
    report.walkable_km2 = walkable.iter().filter(|w| **w).count() as f32 * shape.spacing().powi(2) / 1.0e6;
    for target in targets {
        let p = [target.position[0], target.position[2]];
        let (c, r) = shape.cell(p);
        let mut reachable = false;
        for dr in -3i64..=3 {
            for dc in -3i64..=3 {
                let (cc, rr) = (c as i64 + dc, r as i64 + dr);
                if cc >= 0 && rr >= 0 && (cc as usize) < n && (rr as usize) < n {
                    reachable |= walkable[rr as usize * n + cc as usize];
                }
            }
        }
        report.targets.push(TargetCheck {
            id: target.id.clone(),
            manifest_y: target.position[1],
            terrain_y: sample(shape, heights, p),
            reachable,
        });
    }
    report
}
