//! Soft framing (STUB, Phase 2): when an interactable is in range (`CameraFramingTarget`, picked by
//! `logic/camera/framing.rs`), the orbit frame is biased toward framing both the Sentinel and it, by a
//! weight that fades in with closeness. Pure maths, tested; not wired yet.

use crate::sdk::camera::config::FramingTuning;
use crate::sdk::camera::modes::framing::frame_both;
use crate::sdk::camera::pose::RigFrame;
use bevy::prelude::*;

/// Pure: framing weight 0..=1 for a target `distance_m` away: 1 at the subject, 0 at `radius_m`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn framing_weight(distance_m: f32, tuning: &FramingTuning) -> f32 {
    if !(distance_m.is_finite() && tuning.radius_m > 0.0) {
        return 0.0;
    }
    (1.0 - distance_m / tuning.radius_m).clamp(0.0, 1.0)
}

/// Pure: `frame` moved part of the way (`weight`) toward the frame that shows both.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn bias_frame(frame: &RigFrame, target: Vec3, weight: f32, tuning: &FramingTuning) -> RigFrame {
    let both = frame_both(frame, target, tuning);
    let w = weight.clamp(0.0, 1.0);
    RigFrame {
        pivot: frame.pivot.lerp(both.pivot, w),
        distance_m: frame.distance_m + (both.distance_m - frame.distance_m) * w,
        ..*frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_and_bias() {
        let t = FramingTuning { enabled: true, radius_m: 6.0, max_pivot_shift_m: 1.2, max_distance_add_m: 1.5 };
        assert!((framing_weight(0.0, &t) - 1.0).abs() < 1e-6);
        assert!((framing_weight(3.0, &t) - 0.5).abs() < 1e-6);
        assert!(framing_weight(9.0, &t).abs() < 1e-6 && framing_weight(f32::NAN, &t).abs() < 1e-6);
        let frame = RigFrame { distance_m: 3.0, fov_deg: 60.0, ..default() };
        let target = Vec3::new(2.0, 0.0, 0.0);
        assert_eq!(bias_frame(&frame, target, 0.0, &t), frame);
        assert_eq!(bias_frame(&frame, target, 1.0, &t).pivot, frame_both(&frame, target, &t).pivot);
        assert!((bias_frame(&frame, target, 0.5, &t).pivot.x - 0.5).abs() < 1e-6);
    }
}
