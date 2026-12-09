//! `Photo` (SLOT, later): free camera with limits, FOV, depth of field, time of day, hide UI. The state
//! and its limits exist so photo mode is easy to add; `PhotoModeRequested` is refused until then.

use bevy::prelude::*;

use crate::sdk::camera::config::CameraTuning;
use crate::sdk::camera::pose::{CameraPose, RigFrame, view_rotation};

/// Photo camera state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoState {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl PhotoState {
    /// Starts at `pose`, FOV clamped to the photo range.
    pub fn from_pose(pose: &CameraPose, tuning: &CameraTuning) -> Self {
        let (yaw, pitch) = pose.yaw_pitch();
        Self {
            position: pose.position,
            yaw,
            pitch,
            fov_deg: pose.fov_deg.clamp(tuning.photo.fov_deg.min, tuning.photo.fov_deg.max),
        }
    }

    pub fn frame(&self) -> RigFrame {
        RigFrame::free(self.position, view_rotation(self.yaw, self.pitch, 0.0), self.fov_deg)
    }
}

/// Pure: keeps the photo camera within `max_distance_m` of the player.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn clamp_to_player(position: Vec3, player: Vec3, max_distance_m: f32) -> Vec3 {
    player + (position - player).clamp_length_max(max_distance_m.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits() {
        let tuning = CameraTuning::fallback();
        let wide = CameraPose { fov_deg: 170.0, ..default() };
        assert!((PhotoState::from_pose(&wide, &tuning).fov_deg - tuning.photo.fov_deg.max).abs() < 1e-6);
        let clamped = clamp_to_player(Vec3::new(100.0, 0.0, 0.0), Vec3::ZERO, 8.0);
        assert!((clamped.length() - 8.0).abs() < 1e-5);
        assert_eq!(clamp_to_player(Vec3::X, Vec3::ZERO, 8.0), Vec3::X);
        assert!(PhotoState::from_pose(&CameraPose::default(), &tuning).frame().compose().is_finite());
    }
}
