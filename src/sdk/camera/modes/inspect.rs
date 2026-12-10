//! `Inspect` (STUB, Phase 2): the held object floats in front of the camera; the mouse turns the
//! object (not the camera); depth of field focuses on it. Pure maths, tested.

use bevy::prelude::*;

use crate::sdk::camera::config::CameraTuning;
use crate::sdk::camera::input::RigInput;
use crate::sdk::camera::modes::ModeOutput;
use crate::sdk::camera::pose::RigFrame;

/// Inspect state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InspectState {
    /// Where the object is held (world).
    pub object: Vec3,
    /// The object's own rotation (turned by the mouse).
    pub object_rotation: Quat,
    /// Lens distance from the object (m).
    pub distance_m: f32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl InspectState {
    pub fn new(object: Vec3, distance_m: f32) -> Self {
        Self { object, object_rotation: Quat::IDENTITY, distance_m }
    }

    /// Pure apart from `self`: the mouse turns the object (yaw about world up, pitch about the camera's
    /// right, which is world +X here because the camera looks north at it); the camera holds still.
    pub fn solve(&mut self, input: &RigInput, tuning: &CameraTuning, base_fov_deg: f32) -> ModeOutput {
        self.object_rotation = rotate_held(self.object_rotation, input.look);
        let frame = RigFrame {
            pivot: self.object,
            distance_m: self.distance_m,
            fov_deg: base_fov_deg * tuning.aim.fov_scale,
            ..default()
        };
        ModeOutput { frame, smoothed: false, collides: false }
    }
}

/// Pure: a held object's rotation after a look delta (radians): x turns it about world up, y about
/// world right.
pub fn rotate_held(rotation: Quat, look: Vec2) -> Quat {
    (Quat::from_rotation_y(look.x) * Quat::from_rotation_x(look.y) * rotation).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_turns_the_object_not_the_camera() {
        let tuning = CameraTuning::fallback();
        let mut state = InspectState::new(Vec3::new(0.0, 1.0, 0.0), 0.7);
        let before = state.solve(&RigInput::default(), &tuning, 60.0).frame.compose();
        let after = state.solve(&RigInput { look: Vec2::new(0.5, 0.0), ..default() }, &tuning, 60.0).frame.compose();
        assert_eq!(before.position, after.position);
        assert!((state.object_rotation.angle_between(Quat::IDENTITY) - 0.5).abs() < 1e-5);
        assert!(((after.position - state.object).length() - 0.7).abs() < 1e-5);
        // Rotations compose and stay normalised.
        let mut r = Quat::IDENTITY;
        for _ in 0..1000 {
            r = rotate_held(r, Vec2::new(0.013, -0.007));
        }
        assert!(r.is_normalized());
    }
}
