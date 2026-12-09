//! `Traversal` (STUB, Phase 2): parkour / climbing assist on top of the orbit. Widens the boom and
//! gently swings toward the wall being climbed; any look input overrides the swing for
//! `override_hold_s`. Reduce motion turns the auto swing off. Pure maths, tested; the mode rules pick it
//! only once climbing exists.

use bevy::prelude::*;

use crate::sdk::camera::config::{CameraTuning, TraversalTuning};
use crate::sdk::camera::input::RigInput;
use crate::sdk::camera::modes::{ModeOutput, OrbitState, ViewPrefs};
use crate::sdk::camera::pose::{RigFrame, angle_delta, wrap_angle, yaw_pitch_of};

/// Traversal state: an orbit plus the wall being climbed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraversalState {
    pub orbit: OrbitState,
    /// Outward normal of the climbed wall (world), if any.
    pub wall_normal: Option<Vec3>,
    /// Seconds the player's own look input still overrides the swing.
    pub override_s: f32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl TraversalState {
    pub fn new(orbit: OrbitState) -> Self {
        Self { orbit, wall_normal: None, override_s: 0.0 }
    }

    pub fn solve(&mut self, input: &RigInput, tuning: &CameraTuning, prefs: ViewPrefs) -> ModeOutput {
        if input.look == Vec2::ZERO {
            self.override_s = (self.override_s - input.dt).max(0.0);
        } else {
            self.override_s = tuning.traversal.override_hold_s;
        }
        let mut out = self.orbit.solve(input, &tuning.orbit, prefs);
        let swing_allowed = prefs.auto_recenter && self.override_s <= 0.0;
        out.frame = traversal_adjust(&out.frame, self.wall_normal, &tuning.traversal, swing_allowed);
        out
    }
}

/// Pure: the traversal frame: boom + `distance_add_m`; if allowed and a wall is known, yaw turned toward
/// facing the wall by at most `swing_deg`.
pub fn traversal_adjust(
    frame: &RigFrame,
    wall_normal: Option<Vec3>,
    tuning: &TraversalTuning,
    swing_allowed: bool,
) -> RigFrame {
    let mut out = RigFrame { distance_m: frame.distance_m + tuning.distance_add_m, ..*frame };
    if let (true, Some(normal)) = (swing_allowed, wall_normal) {
        let flat = normal.with_y(0.0);
        if flat.length_squared() > 1e-6 {
            let (facing_wall, _) = yaw_pitch_of(-flat);
            let max = tuning.swing_deg.to_radians();
            out.yaw = wrap_angle(frame.yaw + angle_delta(frame.yaw, facing_wall).clamp(-max, max));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::sdk::camera::modes::ShoulderSide;

    #[test]
    fn widens_and_swings_at_most_the_limit() {
        let tuning = CameraTuning::fallback().traversal;
        let frame = RigFrame { distance_m: 3.0, yaw: 0.0, ..default() };
        // Wall to the west, normal pointing east: facing it = yaw +90.
        let out = traversal_adjust(&frame, Some(Vec3::X), &tuning, true);
        assert!((out.distance_m - 3.0 - tuning.distance_add_m).abs() < 1e-6);
        assert!((out.yaw - tuning.swing_deg.to_radians()).abs() < 1e-5);
        assert!((traversal_adjust(&frame, Some(Vec3::X), &tuning, false).yaw).abs() < 1e-6, "no swing when off");
        assert!((traversal_adjust(&frame, Some(Vec3::Y), &tuning, true).yaw).abs() < 1e-6, "a floor has no facing");
        let close = RigFrame { yaw: FRAC_PI_2 - 0.05, ..frame };
        assert!(
            (traversal_adjust(&close, Some(Vec3::X), &tuning, true).yaw - FRAC_PI_2).abs() < 1e-5,
            "small swings land exactly"
        );
    }

    #[test]
    fn look_input_overrides_the_swing_for_a_while() {
        let tuning = CameraTuning::fallback();
        let prefs = ViewPrefs { fov_deg: 60.0, smooth_look: true, auto_recenter: true };
        let mut state = TraversalState::new(OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right));
        state.wall_normal = Some(Vec3::X);
        state.solve(&RigInput { look: Vec2::new(0.001, 0.0), dt: 0.1, ..default() }, &tuning, prefs);
        let held = state.solve(&RigInput { dt: 0.1, ..default() }, &tuning, prefs);
        assert!(held.frame.yaw.abs() < 0.01, "overridden");
        let mut swung = held;
        for _ in 0..30 {
            swung = state.solve(&RigInput { dt: 0.1, ..default() }, &tuning, prefs);
        }
        assert!(swung.frame.yaw > 0.3, "swings after the hold: {}", swung.frame.yaw);
    }
}
