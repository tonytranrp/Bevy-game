//! `Framing` (STUB, Phase 2): soft framing of an interactable on top of the orbit. Shifts the pivot
//! toward the interactable (at most `max_pivot_shift_m`) and lengthens the boom (at most
//! `max_distance_add_m`) so both the Sentinel and the target fit the view. Never a hard lock: look
//! input still turns the orbit. Pure maths, tested.

use bevy::prelude::*;

use crate::sdk::camera::config::{CameraTuning, FramingTuning};
use crate::sdk::camera::input::RigInput;
use crate::sdk::camera::modes::{ModeOutput, OrbitState, ViewPrefs};
use crate::sdk::camera::pose::RigFrame;

/// Framing state: an orbit plus the point to frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramingState {
    pub orbit: OrbitState,
    pub target: Option<Vec3>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl FramingState {
    pub fn new(orbit: OrbitState) -> Self {
        Self { orbit, target: None }
    }

    pub fn solve(&mut self, input: &RigInput, tuning: &CameraTuning, prefs: ViewPrefs) -> ModeOutput {
        let mut out = self.orbit.solve(input, &tuning.orbit, prefs);
        if let Some(target) = self.target {
            out.frame = frame_both(&out.frame, target, &tuning.framing);
        }
        out
    }
}

/// Pure: the frame shifted and widened so the pivot's subject and `target` both fit.
pub fn frame_both(frame: &RigFrame, target: Vec3, tuning: &FramingTuning) -> RigFrame {
    let offset = target - frame.pivot;
    let separation = offset.length();
    if !separation.is_finite() || separation < 1e-4 {
        return *frame;
    }
    let shift = (offset * 0.5).clamp_length_max(tuning.max_pivot_shift_m.max(0.0));
    // Distance at which half the separation fills half the vertical FOV.
    let half_fov = (frame.fov_deg.to_radians() * 0.5).clamp(0.01, 1.5);
    let needed = separation * 0.5 / half_fov.tan();
    let add = (needed - frame.distance_m).clamp(0.0, tuning.max_distance_add_m.max(0.0));
    RigFrame { pivot: frame.pivot + shift, distance_m: frame.distance_m + add, ..*frame }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> FramingTuning {
        FramingTuning { enabled: true, radius_m: 6.0, max_pivot_shift_m: 1.2, max_distance_add_m: 1.5 }
    }

    #[test]
    fn shifts_toward_the_target_within_limits() {
        let frame = RigFrame { pivot: Vec3::ZERO, distance_m: 3.0, fov_deg: 60.0, ..default() };
        let near = frame_both(&frame, Vec3::new(1.0, 0.0, 0.0), &tuning());
        assert!((near.pivot.x - 0.5).abs() < 1e-6, "half way");
        assert!((near.distance_m - 3.0).abs() < 1e-6, "already fits");
        let far = frame_both(&frame, Vec3::new(10.0, 0.0, 0.0), &tuning());
        assert!((far.pivot.x - 1.2).abs() < 1e-5, "capped shift");
        assert!((far.distance_m - 4.5).abs() < 1e-5, "capped widening");
        assert_eq!(frame_both(&frame, Vec3::ZERO, &tuning()), frame, "nothing to frame");
        assert_eq!(frame_both(&frame, Vec3::splat(f32::NAN), &tuning()), frame);
    }
}
