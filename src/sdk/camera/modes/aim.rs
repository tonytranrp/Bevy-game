//! `Aim`: shoulder aim for the chemistry abilities. Closer boom (`aim.distance_m`), narrower FOV, a
//! fixed shoulder offset and a crosshair ray from the lens through the screen centre. Maths complete;
//! the Aim action (right mouse button) shows it, strafe facing comes from `logic/camera/facing.rs`.

use bevy::prelude::*;

use super::ModeOutput;
use crate::sdk::camera::config::CameraTuning;
use crate::sdk::camera::input::RigInput;
#[cfg(test)]
use crate::sdk::camera::pose::CameraPose;
use crate::sdk::camera::pose::{RigFrame, wrap_angle};

/// Aim state: the view direction (shared with the orbit through take-over).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimState {
    pub yaw: f32,
    pub pitch: f32,
}

impl AimState {
    pub fn new(yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch }
    }

    /// Takes over the previous camera's view direction (pitch kept in the orbit limits).
    pub fn take_view(&mut self, yaw: f32, pitch: f32, tuning: &CameraTuning) {
        let limits = tuning.orbit.pitch_deg;
        self.yaw = wrap_angle(yaw);
        self.pitch = pitch.clamp(limits.min.to_radians(), limits.max.to_radians());
    }

    /// Pure apart from `self`: one frame.
    /// `base_fov_deg`: the player's explore FOV; aiming narrows it by `aim.fov_scale`.
    pub fn solve(&mut self, input: &RigInput, tuning: &CameraTuning, base_fov_deg: f32) -> ModeOutput {
        let limits = tuning.orbit.pitch_deg;
        self.yaw = wrap_angle(self.yaw - input.look.x);
        self.pitch = (self.pitch - input.look.y).clamp(limits.min.to_radians(), limits.max.to_radians());
        let aim = &tuning.aim;
        let frame = RigFrame {
            pivot: input.target.translation + Vec3::Y * aim.pivot_height_m,
            yaw: self.yaw,
            pitch: self.pitch,
            roll: 0.0,
            distance_m: aim.distance_m,
            shoulder_m: aim.shoulder_offset_m,
            fov_deg: base_fov_deg * aim.fov_scale,
        };
        ModeOutput { frame, smoothed: true, collides: true }
    }
}

/// Pure: the crosshair ray (from the lens through the screen centre) and the point it aims at within
/// `max_range_m`: the first hit `hit_distance` if any, else the end of the range. For the chemistry
/// abilities; only tests call it until they exist.
#[cfg(test)]
pub fn crosshair_target(pose: &CameraPose, hit_distance: Option<f32>, max_range_m: f32) -> (Ray3d, Vec3) {
    let direction = Dir3::new(pose.forward()).unwrap_or(Dir3::NEG_Z);
    let ray = Ray3d::new(pose.position, direction);
    let reach = hit_distance.filter(|d| d.is_finite() && *d >= 0.0).map_or(max_range_m, |d| d.min(max_range_m));
    (ray, ray.get_point(reach))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_is_closer_and_narrower_than_orbit() {
        let tuning = CameraTuning::fallback();
        let mut aim = AimState::new(0.0, 0.0);
        let out = aim.solve(&RigInput::default(), &tuning, tuning.fov.default_deg);
        assert!(out.frame.distance_m < tuning.orbit.distance_m.default);
        assert!(out.frame.fov_deg < tuning.fov.default_deg);
        assert!(out.frame.shoulder_m > 0.0, "over the right shoulder");
        aim.solve(&RigInput { look: Vec2::new(0.0, 50.0), ..default() }, &tuning, tuning.fov.default_deg);
        assert!((aim.pitch - tuning.orbit.pitch_deg.min.to_radians()).abs() < 1e-6, "pitch limited");
        aim.take_view(7.0, 9.0, &tuning);
        assert!(
            aim.yaw.abs() <= std::f32::consts::PI && (aim.pitch - tuning.orbit.pitch_deg.max.to_radians()).abs() < 1e-6
        );
    }

    #[test]
    fn crosshair_ray() {
        let pose = CameraPose { position: Vec3::new(0.0, 2.0, 0.0), ..default() };
        let (ray, point) = crosshair_target(&pose, None, 100.0);
        assert!((ray.origin - pose.position).length() < 1e-6);
        assert!((point - Vec3::new(0.0, 2.0, -100.0)).length() < 1e-4);
        let (_, hit) = crosshair_target(&pose, Some(12.0), 100.0);
        assert!((hit.z + 12.0).abs() < 1e-4);
        let (_, far) = crosshair_target(&pose, Some(500.0), 100.0);
        assert!((far.z + 100.0).abs() < 1e-4, "clamped to the range");
        let (_, bad) = crosshair_target(&pose, Some(f32::NAN), 50.0);
        assert!((bad.z + 50.0).abs() < 1e-4);
    }
}
