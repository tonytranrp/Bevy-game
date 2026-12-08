//! `AuthoredShot` (STUB, Phase 2): a hand-placed camera (position, look-at point, FOV) that plays with
//! an interaction animation. Data in RON or a glTF empty later.

use bevy::prelude::*;

use crate::sdk::camera::pose::CameraPose;

/// A hand-placed shot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthoredShot {
    pub position: Vec3,
    pub look_at: Vec3,
    pub fov_deg: f32,
}

impl AuthoredShot {
    /// Pure: the pose (looks at `look_at`; a look-at on the position looks north).
    pub fn pose(&self) -> CameraPose {
        let direction = self.look_at - self.position;
        let rotation = if direction.length_squared() > 1e-8 {
            Transform::from_translation(self.position).looking_at(self.look_at, Vec3::Y).rotation
        } else {
            Quat::IDENTITY
        };
        CameraPose { position: self.position, rotation, fov_deg: self.fov_deg, focus_distance_m: direction.length() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_at_the_point() {
        let shot = AuthoredShot { position: Vec3::new(2.0, 3.0, 4.0), look_at: Vec3::ZERO, fov_deg: 35.0 };
        let pose = shot.pose();
        assert!((pose.forward() - (-shot.position).normalize()).length() < 1e-5);
        assert!((pose.focus_distance_m - shot.position.length()).abs() < 1e-5);
        let degenerate = AuthoredShot { look_at: shot.position, ..shot }.pose();
        assert!(degenerate.is_finite());
    }
}
