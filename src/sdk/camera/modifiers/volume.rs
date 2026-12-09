//! Camera volumes / interiors (STUB, Phase 2): inside a `CameraVolume` with an interior preset the
//! boom is shorter and the pivot lower, blended in by a weight. Pure maths, tested.

use bevy::prelude::*;

use crate::sdk::camera::config::CameraPreset;
use crate::sdk::camera::pose::RigFrame;

/// An axis-aligned box that applies a camera preset while the target is inside.
#[derive(Component, Debug, Clone, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub struct CameraVolume {
    pub min: Vec3,
    pub max: Vec3,
    /// A key of `camera.ron` `presets`.
    pub preset: String,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl CameraVolume {
    /// True if `point` is inside (bounds included).
    pub fn contains(&self, point: Vec3) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }
}

/// Pure: `frame` with the preset applied by `weight` (0 = unchanged, 1 = the preset's distance and
/// pivot height above `feet_y`).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn apply_preset(frame: &RigFrame, preset: CameraPreset, feet_y: f32, weight: f32) -> RigFrame {
    let w = weight.clamp(0.0, 1.0);
    let pivot_y = feet_y + preset.pivot_height_m;
    RigFrame {
        distance_m: frame.distance_m + (preset.distance_m - frame.distance_m) * w,
        pivot: frame.pivot.with_y(frame.pivot.y + (pivot_y - frame.pivot.y) * w),
        ..*frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_and_blends() {
        let volume = CameraVolume { min: Vec3::ZERO, max: Vec3::splat(4.0), preset: "lab_interior".to_owned() };
        assert!(volume.contains(Vec3::splat(2.0)) && volume.contains(Vec3::ZERO));
        assert!(!volume.contains(Vec3::new(5.0, 1.0, 1.0)));
        let frame = RigFrame { pivot: Vec3::new(0.0, 1.55, 0.0), distance_m: 3.5, ..default() };
        let preset = CameraPreset { distance_m: 2.2, pivot_height_m: 1.4 };
        assert_eq!(apply_preset(&frame, preset, 0.0, 0.0), frame);
        let full = apply_preset(&frame, preset, 0.0, 1.0);
        assert!((full.distance_m - 2.2).abs() < 1e-6 && (full.pivot.y - 1.4).abs() < 1e-6);
        let half = apply_preset(&frame, preset, 0.0, 0.5);
        assert!((half.distance_m - 2.85).abs() < 1e-5);
    }
}
