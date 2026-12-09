//! `Interaction` (STUB, Phase 2): a smooth push-in toward the hands / object over `duration_s`,
//! ending `distance_m` from the focus point with a narrower FOV. Pure maths, tested; no virtual camera
//! uses it yet (`CameraInteractionRequested` is refused until Phase 2).

use bevy::prelude::*;

use crate::sdk::animation::timeline::Ease;
use crate::sdk::camera::pose::{CameraPose, blend_poses};

/// A push-in from a start pose toward a focus point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PushIn {
    pub from: CameraPose,
    pub focus: Vec3,
    pub distance_m: f32,
    pub fov_deg: f32,
    pub duration_s: f32,
    pub elapsed_s: f32,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
impl PushIn {
    pub fn new(from: CameraPose, focus: Vec3, distance_m: f32, fov_deg: f32, duration_s: f32) -> Self {
        Self { from, focus, distance_m, fov_deg, duration_s, elapsed_s: 0.0 }
    }

    /// Pure: the end pose: on the line from the focus to the start, `distance_m` from the focus,
    /// looking at it.
    pub fn end_pose(&self) -> CameraPose {
        let back = (self.from.position - self.focus).normalize_or(Vec3::Z);
        let position = self.focus + back * self.distance_m.max(0.0);
        let rotation = Transform::from_translation(position).looking_at(self.focus, Vec3::Y).rotation;
        CameraPose { position, rotation, fov_deg: self.fov_deg, focus_distance_m: self.distance_m }
    }

    /// Progress 0..=1.
    pub fn progress(&self) -> f32 {
        if self.duration_s > 0.0 { (self.elapsed_s / self.duration_s).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// Advances and returns the pose (ease in-out).
    pub fn solve(&mut self, dt: f32) -> CameraPose {
        self.elapsed_s += dt.max(0.0);
        blend_poses(&self.from, &self.end_pose(), self.progress(), Ease::CubicInOut)
    }

    /// True once fully pushed in.
    pub fn finished(&self) -> bool {
        self.progress() >= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_in_ends_at_the_distance_looking_at_the_focus() {
        let from = CameraPose { position: Vec3::new(0.0, 2.0, 5.0), ..default() };
        let mut push = PushIn::new(from, Vec3::new(0.0, 1.0, 0.0), 1.5, 45.0, 0.4);
        let start = push.solve(0.0);
        assert!((start.position - from.position).length() < 1e-6);
        let mut last = start;
        for _ in 0..30 {
            let pose = push.solve(0.016);
            assert!((pose.position - last.position).length() < 0.5, "continuous");
            last = pose;
        }
        assert!(push.finished());
        assert!(((last.position - push.focus).length() - 1.5).abs() < 1e-4);
        assert!((last.forward() - (push.focus - last.position).normalize()).length() < 1e-4);
        assert!((last.fov_deg - 45.0).abs() < 1e-4);
        assert!(PushIn::new(from, Vec3::ZERO, 1.0, 40.0, 0.0).finished(), "zero duration = instant");
    }
}
