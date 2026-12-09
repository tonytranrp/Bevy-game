//! `DevFree` (REAL, dev feature): free fly. Look input turns, the walk input flies along the view
//! (forward includes pitch, so look up and walk to climb); sprint multiplies the speed. Our own pure
//! solve: Bevy's `FreeCamera` reads raw keys, grabs the cursor and writes `Transform` itself (see
//! `Design/GAME-Camera.md` s14).

use bevy::prelude::*;

use crate::sdk::camera::config::DevFreeTuning;
use crate::sdk::camera::input::RigInput;
use crate::sdk::camera::pose::{CameraPose, RigFrame, view_rotation, wrap_angle};

/// Pitch is kept just short of straight up/down.
const PITCH_LIMIT: f32 = std::f32::consts::FRAC_PI_2 - 0.01;

/// Free-fly state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DevFreeState {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl DevFreeState {
    /// Starts at `pose`.
    pub fn from_pose(pose: &CameraPose) -> Self {
        let (yaw, pitch) = pose.yaw_pitch();
        Self { position: pose.position, yaw, pitch }
    }

    /// Pure apart from `self`: one frame.
    pub fn solve(&mut self, input: &RigInput, tuning: DevFreeTuning, fov_deg: f32) -> RigFrame {
        self.yaw = wrap_angle(self.yaw - input.look.x);
        self.pitch = (self.pitch - input.look.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let rotation = view_rotation(self.yaw, self.pitch, 0.0);
        let speed = tuning.speed_mps * if input.sprint { tuning.sprint_multiplier } else { 1.0 };
        let wish = rotation * Vec3::new(input.move_input.x, 0.0, -input.move_input.y);
        self.position += wish.clamp_length_max(1.0) * speed * input.dt;
        RigFrame::free(self.position, rotation, fov_deg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> DevFreeTuning {
        DevFreeTuning { speed_mps: 10.0, sprint_multiplier: 3.0 }
    }

    #[test]
    fn flies_along_the_view() {
        let mut state = DevFreeState::from_pose(&CameraPose::default());
        let frame = state.solve(&RigInput { move_input: Vec2::Y, dt: 0.5, ..default() }, tuning(), 60.0);
        assert!((frame.pivot - Vec3::new(0.0, 0.0, -5.0)).length() < 1e-4, "{}", frame.pivot);
        state.solve(&RigInput { move_input: Vec2::X, sprint: true, dt: 0.1, ..default() }, tuning(), 60.0);
        assert!((state.position.x - 3.0).abs() < 1e-4, "right at sprint speed");
        // Look up, fly up.
        let mut up = DevFreeState::from_pose(&CameraPose::default());
        up.solve(&RigInput { look: Vec2::new(0.0, -10.0), ..default() }, tuning(), 60.0);
        assert!((up.pitch - PITCH_LIMIT).abs() < 1e-6);
        up.solve(&RigInput { move_input: Vec2::Y, dt: 1.0, ..default() }, tuning(), 60.0);
        assert!(up.position.y > 9.0);
    }

    #[test]
    fn starts_where_the_last_camera_was() {
        let pose =
            CameraPose { position: Vec3::new(1.0, 2.0, 3.0), rotation: view_rotation(0.5, -0.3, 0.0), ..default() };
        let mut state = DevFreeState::from_pose(&pose);
        let frame = state.solve(&RigInput::default(), tuning(), 60.0);
        assert!((frame.compose().position - pose.position).length() < 1e-5);
        assert!(frame.compose().rotation.angle_between(pose.rotation) < 1e-4);
    }
}
