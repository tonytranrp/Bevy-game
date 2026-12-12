//! Climbing, stamina and slide tuning (`controller.ron` sections `climb`, `stamina`, `slide`;
//! `Design/Research/04_traversal_and_climbing.md` s2.2, s3.3, s3.5, s4.2). Part of [`super::ControllerTuning`].

use serde::Deserialize;

use crate::sdk::world::validate::WorldDataError;

/// Climbing a wall: what counts as a climbable face, how fast the body moves on it and how it leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ClimbTuning {
    /// Wall probes (sphere sweeps toward the wall) at these heights above the feet; two must hit.
    pub probe_heights_m: [f32; 3],
    pub probe_radius_m: f32,
    /// How far in front of the capsule a wall is still grabbed (m).
    pub reach_m: f32,
    /// A face is a wall from this steepness (degrees from horizontal) ...
    pub min_wall_deg: f32,
    /// ... and an untagged one (no `SurfaceKind`) is climbable from this steepness.
    pub untagged_min_deg: f32,
    /// How far past vertical an overhang may lean (deg).
    pub max_overhang_deg: f32,
    /// The probe normals must agree within this angle (deg): a corner or a rubble pile is no wall.
    pub max_normal_spread_deg: f32,
    pub up_mps: f32,
    pub side_mps: f32,
    pub down_mps: f32,
    /// Gap between the capsule and the wall while climbing (m).
    pub wall_gap_m: f32,
    /// Walking into a climbable wall grabs it after this long (s); from the air it grabs at once.
    pub enter_hold_s: f32,
    /// No grab while falling faster than this (m/s).
    pub max_catch_fall_mps: f32,
    /// After letting go or jumping off, no new grab for this long (s).
    pub regrab_s: f32,
    /// Climbing down with ground this close below the feet steps off (m).
    pub ground_exit_m: f32,
    /// Jumping off: speed away from the wall (m/s) and the share of the jump height.
    pub jump_off_out_mps: f32,
    pub jump_off_height_scale: f32,
    /// Out of stamina: the body slips down for this long (s), then falls.
    pub slip_s: f32,
    /// Hands over the top: the climb-over mantle takes this long (s).
    pub top_out_s: f32,
}

/// The stamina pool (climbing only for now; sprint is free, s3.3).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct StaminaTuning {
    pub max: f32,
    /// Regeneration per second once `regen_delay_s` passed since the last drain, only on walkable ground.
    pub regen_per_s: f32,
    pub regen_delay_s: f32,
    /// Drain while climbing (moving / holding still).
    pub climb_per_s: f32,
    pub hold_per_s: f32,
    /// A climb needs at least this much to start; after running out, "recovered" is reported here.
    pub start_min: f32,
}

/// Sliding down ground steeper than the walkable angle (`walk.max_slope_deg`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SlideTuning {
    /// Steeper than `walk.max_slope_deg` for this long starts a slide (s).
    pub enter_s: f32,
    /// Flatter than this for `exit_s` ends it (hysteresis).
    pub exit_deg: f32,
    pub exit_s: f32,
    /// Downhill speed the slide steers toward, and the most the stick adds sideways (m/s).
    pub max_mps: f32,
    pub steer_mps: f32,
    /// Ground within this distance below the body centre counts as under the body (m).
    pub ground_probe_m: f32,
}

impl ClimbTuning {
    /// The built-in values (identical to the shipped file).
    pub fn fallback() -> Self {
        Self {
            probe_heights_m: [0.6, 1.2, 1.8],
            probe_radius_m: 0.2,
            reach_m: 0.5,
            min_wall_deg: 65.0,
            untagged_min_deg: 70.0,
            max_overhang_deg: 15.0,
            max_normal_spread_deg: 30.0,
            up_mps: 0.8,
            side_mps: 1.0,
            down_mps: 1.2,
            wall_gap_m: 0.15,
            enter_hold_s: 0.25,
            max_catch_fall_mps: 8.0,
            regrab_s: 0.4,
            ground_exit_m: 0.3,
            jump_off_out_mps: 3.0,
            jump_off_height_scale: 0.6,
            slip_s: 0.5,
            top_out_s: 1.2,
        }
    }
}

impl StaminaTuning {
    /// The built-in values (identical to the shipped file).
    pub fn fallback() -> Self {
        Self { max: 100.0, regen_per_s: 25.0, regen_delay_s: 1.5, climb_per_s: 8.0, hold_per_s: 3.0, start_min: 20.0 }
    }
}

impl SlideTuning {
    /// The built-in values (identical to the shipped file).
    pub fn fallback() -> Self {
        Self { enter_s: 0.1, exit_deg: 40.0, exit_s: 0.15, max_mps: 8.0, steer_mps: 2.0, ground_probe_m: 1.6 }
    }
}

/// Every rule of the three sections (`max_slope_deg` = the walkable angle, where slides start).
pub fn validate(
    climb: &ClimbTuning,
    stamina: &StaminaTuning,
    slide: &SlideTuning,
    max_slope_deg: f32,
    errors: &mut Vec<WorldDataError>,
) {
    let c = climb;
    let positive = [
        c.probe_radius_m,
        c.reach_m,
        c.up_mps,
        c.side_mps,
        c.down_mps,
        c.wall_gap_m,
        c.enter_hold_s,
        c.max_catch_fall_mps,
        c.ground_exit_m,
        c.jump_off_out_mps,
        c.jump_off_height_scale,
        c.slip_s,
        c.top_out_s,
        stamina.max,
        stamina.regen_per_s,
        stamina.climb_per_s,
        slide.enter_s,
        slide.exit_s,
        slide.max_mps,
        slide.ground_probe_m,
    ];
    if positive.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
        bad(errors, "climb / stamina / slide: speeds, distances, times and the pool must be > 0");
    }
    let non_negative =
        [c.regrab_s, c.max_overhang_deg, stamina.regen_delay_s, stamina.hold_per_s, stamina.start_min, slide.steer_mps];
    if non_negative.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
        bad(errors, "climb / stamina / slide: delays, drains and limits must be >= 0");
    }
    if !(c.probe_heights_m.windows(2).all(|w| matches!(w, [a, b] if a < b))
        && c.probe_heights_m.first().is_some_and(|h| *h > 0.0))
    {
        bad(errors, "climb.probe_heights_m: > 0 and rising");
    }
    if !(0.0 < c.min_wall_deg && c.min_wall_deg <= c.untagged_min_deg && c.untagged_min_deg <= 90.0) {
        bad(errors, "climb: 0 < min_wall_deg <= untagged_min_deg <= 90");
    }
    if !(c.max_overhang_deg < 45.0 && c.max_normal_spread_deg > 0.0 && c.max_normal_spread_deg < 90.0) {
        bad(errors, "climb: max_overhang_deg < 45, 0 < max_normal_spread_deg < 90");
    }
    if c.jump_off_height_scale > 1.0 {
        bad(errors, "climb.jump_off_height_scale: at most 1");
    }
    if stamina.start_min > stamina.max {
        bad(errors, "stamina.start_min: at most max");
    }
    if !(0.0 < slide.exit_deg && slide.exit_deg < max_slope_deg) {
        bad(errors, "slide.exit_deg: in (0, walk.max_slope_deg)");
    }
}

fn bad(errors: &mut Vec<WorldDataError>, what: &str) {
    errors.push(WorldDataError::BadNumber { what: what.to_owned() });
}
