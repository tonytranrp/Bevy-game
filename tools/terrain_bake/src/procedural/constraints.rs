//! Exact constraints, applied last (after erosion): flat pads at their pinned heights with a smootherstep
//! falloff, and roads graded to a maximum slope along their length with flat cross-sections and
//! cut / fill banks at the angle of repose.

use super::field::{Shape, sample};
use super::geom::{Polyline, lerp, rounded_rect_sdf, smootherstep};
use super::recipe::{Pad, Recipe, Road};

/// Cut / fill bank slope (tan 34 deg).
const BANK_SLOPE: f32 = 0.6745;
/// Banks stop growing this far past the shoulder (m): beyond it the road blends out (no terraces).
const BANK_REACH_M: f32 = 40.0;
/// Moving-average window of the road profile before grading (m).
const SMOOTH_WINDOW_M: usize = 25;

/// Pad shaping at `p`.
pub fn pad(pad: &Pad, p: [f32; 2], h: f32) -> f32 {
    let sdf = rounded_rect_sdf(pad.at, pad.half_extents, pad.corner_m, p);
    let weight = 1.0 - smootherstep(0.0, pad.falloff_m, sdf);
    lerp(h, pad.height_m, weight)
}

/// A graded road: height per polyline point and the steepest grade left.
#[derive(Debug, Clone)]
pub struct RoadProfile {
    pub heights: Vec<f32>,
    pub max_grade: f32,
    pub length_m: f32,
    /// Extra length the road would need to reach its end height at `max_grade` (0 = enough).
    pub deficit_m: f32,
}

/// Grades a height list sampled every `step` metres: pinned ends, |dz/ds| <= `grade` where possible.
pub fn grade_limit(raw: &[f32], step: f32, grade: f32, start: f32, end: f32) -> Vec<f32> {
    let n = raw.len();
    let mut z = raw.to_vec();
    if n == 0 {
        return z;
    }
    // When the ends cannot be joined at `grade`, grade evenly at the smallest grade that can.
    let length = step * (n.saturating_sub(1)) as f32;
    let grade = if length > 0.0 { grade.max((end - start).abs() / length * 1.001) } else { grade };
    let dz = grade * step;
    z[0] = start;
    for i in 1..n {
        z[i] = z[i].clamp(z[i - 1] - dz, z[i - 1] + dz);
    }
    z[n - 1] = end;
    for i in (0..n - 1).rev() {
        z[i] = z[i].clamp(z[i + 1] - dz, z[i + 1] + dz);
    }
    z[0] = start;
    z
}

/// The profile of `road` over the current heights.
pub fn road_profile(shape: Shape, heights: &[f32], road: &Road, line: &Polyline) -> RoadProfile {
    let raw: Vec<f32> = line.points.iter().map(|p| sample(shape, heights, *p)).collect();
    let half = SMOOTH_WINDOW_M / 2;
    let smooth: Vec<f32> = (0..raw.len())
        .map(|i| {
            let window = &raw[i.saturating_sub(half)..(i + half + 1).min(raw.len())];
            window.iter().sum::<f32>() / window.len() as f32
        })
        .collect();
    let step = if line.points.len() > 1 { line.length() / (line.points.len() - 1) as f32 } else { 1.0 };
    let heights = grade_limit(&smooth, step, road.max_grade, road.start_m, road.end_m);
    let max_grade = heights.windows(2).fold(0.0f32, |m, pair| m.max((pair[1] - pair[0]).abs() / step));
    let needed = (road.end_m - road.start_m).abs() / road.max_grade;
    RoadProfile { heights, max_grade, length_m: line.length(), deficit_m: (needed - line.length()).max(0.0) }
}

/// Road shaping at `p` (`profiles` in recipe order).
pub fn roads(recipe: &Recipe, lines: &[Polyline], profiles: &[RoadProfile], p: [f32; 2], h: f32) -> f32 {
    let mut h = h;
    for ((road, line), profile) in recipe.roads.iter().zip(lines).zip(profiles) {
        let Some(c) = line.closest(p) else { continue };
        let index = line.arc.partition_point(|a| *a < c.s).min(profile.heights.len().saturating_sub(1));
        let Some(z) = profile.heights.get(index).copied() else { continue };
        let edge = road.width_m * 0.5 + road.shoulder_m;
        if c.d <= edge {
            h = z;
        } else {
            let bank = (c.d - edge) * BANK_SLOPE;
            let banked = h.clamp(z - bank, z + bank);
            h = lerp(banked, h, super::geom::smoothstep(edge + BANK_REACH_M * 0.6, edge + BANK_REACH_M, c.d));
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_limit_respects_the_grade_and_the_pins() {
        let raw: Vec<f32> = (0..200).map(|i| if i < 100 { 0.0 } else { 40.0 }).collect();
        let z = grade_limit(&raw, 1.0, 0.1, 0.0, 15.0);
        let steep = grade_limit(&raw, 1.0, 0.05, 0.0, 30.0);
        assert!(
            (steep[199] - 30.0).abs() < 1e-4
                && steep.windows(2).all(|p| (p[1] - p[0]).abs() <= 30.0 / 199.0 * 1.002 + 1e-5)
        );
        assert_eq!(z[0], 0.0);
        assert_eq!(z[199], 15.0);
        assert!(z.windows(2).all(|pair| (pair[1] - pair[0]).abs() <= 0.1 + 1e-5), "{z:?}");
    }

    #[test]
    fn pad_is_exact_inside_and_untouched_far_away() {
        let pad = Pad {
            name: "p".into(),
            at: [0.0, 0.0],
            height_m: 50.0,
            half_extents: [6.0, 6.0],
            corner_m: 6.0,
            falloff_m: 20.0,
        };
        assert_eq!(super::pad(&pad, [3.0, 0.0], 10.0), 50.0);
        assert_eq!(super::pad(&pad, [40.0, 0.0], 10.0), 10.0);
        let mid = super::pad(&pad, [16.0, 0.0], 10.0);
        assert!(mid > 10.0 && mid < 50.0);
    }
}
