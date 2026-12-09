//! `Fixed` (REAL): a camera at a fixed spot (screenshot spots, `SENTINEL_CAMERA_SPOT`; later zone shots).

use bevy::prelude::*;

use crate::sdk::camera::config::CameraSpot;
use crate::sdk::camera::pose::{RigFrame, view_rotation};

/// A fixed world position and view direction (degrees: yaw 0 = north, +90 = west; pitch + up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedShot {
    pub position: Vec3,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
}

impl FixedShot {
    /// The frame (FOV from the player's view setting).
    pub fn frame(&self, fov_deg: f32) -> RigFrame {
        RigFrame::free(
            self.position,
            view_rotation(self.yaw_deg.to_radians(), self.pitch_deg.to_radians(), 0.0),
            fov_deg,
        )
    }

    /// Pure: the shot of a config spot. `ground` = terrain height at the spot's X/Z (for
    /// `above_ground` spots; without ground the height is taken as absolute).
    pub fn from_spot(spot: &CameraSpot, ground: Option<f32>) -> Self {
        let [x, y, z] = spot.position;
        let height = match (spot.above_ground, ground) {
            (true, Some(ground)) => ground + y,
            (true, None) | (false, _) => y,
        };
        Self { position: Vec3::new(x, height, z), yaw_deg: spot.yaw_deg, pitch_deg: spot.pitch_deg }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn spot_heights_and_direction() {
        let spot = CameraSpot {
            name: "a".to_owned(),
            position: [10.0, 1.7, -4.0],
            above_ground: true,
            yaw_deg: 90.0,
            pitch_deg: 0.0,
        };
        assert_exact_eq!(FixedShot::from_spot(&spot, Some(100.0)).position.y, 101.7);
        assert_exact_eq!(FixedShot::from_spot(&spot, None).position.y, 1.7);
        let absolute = CameraSpot { above_ground: false, ..spot.clone() };
        assert_exact_eq!(FixedShot::from_spot(&absolute, Some(100.0)).position.y, 1.7);
        let pose = FixedShot::from_spot(&spot, Some(0.0)).frame(55.0).compose();
        assert!((pose.forward() - Vec3::NEG_X).length() < 1e-5, "yaw +90 looks west");
        assert!((pose.position - Vec3::new(10.0, 1.7, -4.0)).length() < 1e-5);
        assert_exact_eq!(pose.fov_deg, 55.0);
    }
}
