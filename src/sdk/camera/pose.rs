//! [`CameraPose`] (what a camera shows), [`RigFrame`] (the orbit-style parameters every mode solves to)
//! and pose blending. Pure: no ECS access.
//!
//! Conventions: yaw turns left (counter-clockwise seen from above) about +Y, 0 = looking north (-Z);
//! pitch is the view pitch, + looks up, - looks down (the camera then sits above the pivot). The
//! camera looks along its local -Z, like every Bevy camera.

use bevy::prelude::*;

use crate::sdk::animation::timeline::Ease;

/// What a camera shows: the result of a mode, its modifiers and the brain's blend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// World position of the lens.
    pub position: Vec3,
    /// World rotation (looks along local -Z), roll included.
    pub rotation: Quat,
    /// Vertical field of view (degrees).
    pub fov_deg: f32,
    /// Distance to the subject in focus (m), for depth of field.
    pub focus_distance_m: f32,
}

impl Default for CameraPose {
    fn default() -> Self {
        Self { position: Vec3::ZERO, rotation: Quat::IDENTITY, fov_deg: 60.0, focus_distance_m: 3.5 }
    }
}

impl CameraPose {
    /// Every number finite and the rotation normalised.
    pub fn is_finite(&self) -> bool {
        self.position.is_finite()
            && self.rotation.is_finite()
            && self.rotation.is_normalized()
            && self.fov_deg.is_finite()
            && self.focus_distance_m.is_finite()
    }

    /// Direction the camera looks at.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// The pose as a `Transform` (scale 1).
    #[cfg(test)]
    pub fn transform(&self) -> Transform {
        Transform { translation: self.position, rotation: self.rotation, scale: Vec3::ONE }
    }

    /// Yaw and pitch (radians) of the view direction, roll ignored.
    pub fn yaw_pitch(&self) -> (f32, f32) {
        yaw_pitch_of(self.forward())
    }
}

/// Yaw and pitch (radians) of a direction (any length > 0); a zero vector gives (0, 0).
pub fn yaw_pitch_of(direction: Vec3) -> (f32, f32) {
    let d = direction.normalize_or_zero();
    if d == Vec3::ZERO {
        return (0.0, 0.0);
    }
    // Looking along -Z with yaw 0: yaw = atan2(-x, -z).
    let yaw = (-d.x).atan2(-d.z);
    let pitch = d.y.clamp(-1.0, 1.0).asin();
    (yaw, pitch)
}

/// Rotation of a camera with `yaw`, `pitch` and `roll` (radians).
pub fn view_rotation(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
}

/// Wraps an angle into `(-PI, PI]`.
pub fn wrap_angle(angle: f32) -> f32 {
    let wrapped = (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    if wrapped <= -std::f32::consts::PI { wrapped + std::f32::consts::TAU } else { wrapped }
}

/// Shortest signed difference `to - from` of two angles, in `(-PI, PI]`.
pub fn angle_delta(from: f32, to: f32) -> f32 {
    wrap_angle(to - from)
}

/// The parameters every mode solves to: a pivot, a view direction and a boom behind it.
/// A free camera (fixed spot, dev free fly) is a frame with `distance_m = 0` and no shoulder offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigFrame {
    /// The point the camera orbits (above the target's shoulders for the orbit modes).
    pub pivot: Vec3,
    /// Radians (see the module conventions).
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Boom length behind the pivot (m).
    pub distance_m: f32,
    /// Sideways offset along the camera's right (m): + right shoulder, - left.
    pub shoulder_m: f32,
    pub fov_deg: f32,
}

impl Default for RigFrame {
    fn default() -> Self {
        Self { pivot: Vec3::ZERO, yaw: 0.0, pitch: 0.0, roll: 0.0, distance_m: 0.0, shoulder_m: 0.0, fov_deg: 60.0 }
    }
}

impl RigFrame {
    /// A free camera at `position` with `rotation` (distance 0).
    pub fn free(position: Vec3, rotation: Quat, fov_deg: f32) -> Self {
        let (yaw, pitch) = yaw_pitch_of(rotation * Vec3::NEG_Z);
        Self { pivot: position, yaw, pitch, fov_deg, ..default() }
    }

    /// Rotation of the view (roll included).
    pub fn rotation(&self) -> Quat {
        view_rotation(self.yaw, self.pitch, self.roll)
    }

    /// Where the camera sits for the full boom length.
    pub fn camera_position(&self) -> Vec3 {
        self.camera_position_at(self.distance_m)
    }

    /// Where the camera sits with a boom of `distance_m` (the collision may shorten it).
    pub fn camera_position_at(&self, distance_m: f32) -> Vec3 {
        let rotation = self.rotation();
        self.pivot + rotation * Vec3::X * self.shoulder_m + rotation * Vec3::Z * distance_m
    }

    /// The pose for the full boom.
    pub fn compose(&self) -> CameraPose {
        self.compose_at(self.camera_position())
    }

    /// The pose with the lens moved to `position` (same rotation and FOV).
    pub fn compose_at(&self, position: Vec3) -> CameraPose {
        CameraPose {
            position,
            rotation: self.rotation(),
            fov_deg: self.fov_deg,
            focus_distance_m: (self.pivot - position).length().max(self.distance_m.max(0.0)),
        }
    }

    /// Every number finite.
    #[cfg(test)]
    pub fn is_finite(&self) -> bool {
        self.pivot.is_finite()
            && [self.yaw, self.pitch, self.roll, self.distance_m, self.shoulder_m, self.fov_deg]
                .iter()
                .all(|v| v.is_finite())
    }
}

/// Eased blend of two poses at linear progress `t` (clamped to 0..=1): position lerp, rotation slerp,
/// FOV and focus lerp.
pub fn blend_poses(from: &CameraPose, to: &CameraPose, t: f32, ease: Ease) -> CameraPose {
    let s = ease.apply(t);
    let mut rotation_to = to.rotation;
    // Slerp the short way.
    if from.rotation.dot(rotation_to) < 0.0 {
        rotation_to = -rotation_to;
    }
    CameraPose {
        position: from.position.lerp(to.position, s),
        rotation: from.rotation.slerp(rotation_to, s).normalize(),
        fov_deg: from.fov_deg + (to.fov_deg - from.fov_deg) * s,
        focus_distance_m: from.focus_distance_m + (to.focus_distance_m - from.focus_distance_m) * s,
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    use proptest::prelude::*;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn yaw_pitch_round_trip() {
        for (yaw, pitch) in [(0.0, 0.0), (FRAC_PI_2, 0.3), (-2.0, -1.1), (3.0, 1.2)] {
            let (y, p) = yaw_pitch_of(view_rotation(yaw, pitch, 0.0) * Vec3::NEG_Z);
            assert!(angle_delta(y, yaw).abs() < 1e-5, "{yaw} -> {y}");
            assert!((p - pitch).abs() < 1e-5);
        }
        assert_eq!(yaw_pitch_of(Vec3::ZERO), (0.0, 0.0));
        // Yaw 0 looks north (-Z), +90 degrees looks west (-X).
        let west = view_rotation(FRAC_PI_2, 0.0, 0.0) * Vec3::NEG_Z;
        assert!((west - Vec3::NEG_X).length() < 1e-6);
    }

    #[test]
    fn wrap_and_delta() {
        assert!((wrap_angle(3.0 * PI) - PI).abs() < 1e-5);
        assert!((wrap_angle(-PI) - PI).abs() < 1e-5, "-PI maps to PI");
        assert!((angle_delta(PI - 0.1, -PI + 0.1) - 0.2).abs() < 1e-5, "shortest way across the seam");
        assert_exact_eq!(angle_delta(0.5, 0.5), 0.0);
    }

    #[test]
    fn frame_places_the_camera_behind_and_above_when_looking_down() {
        let frame = RigFrame { pivot: Vec3::new(0.0, 1.5, 0.0), pitch: -FRAC_PI_4, distance_m: 4.0, ..default() };
        let pose = frame.compose();
        assert!(pose.position.z > 0.0, "behind the pivot (camera looks north)");
        assert!(pose.position.y > 1.5, "above when looking down");
        assert!(((pose.position - frame.pivot).length() - 4.0).abs() < 1e-5);
        // The camera looks at the pivot when there is no shoulder offset.
        let to_pivot = (frame.pivot - pose.position).normalize();
        assert!((to_pivot - pose.forward()).length() < 1e-5);
        // Shoulder: + moves right.
        let right = RigFrame { shoulder_m: 0.5, ..frame }.compose();
        assert!((right.position - pose.position - Vec3::X * 0.5).length() < 1e-5);
    }

    #[test]
    fn free_frame_keeps_position_and_direction() {
        let rotation = view_rotation(1.0, -0.4, 0.0);
        let frame = RigFrame::free(Vec3::new(3.0, 2.0, 1.0), rotation, 55.0);
        let pose = frame.compose();
        assert!((pose.position - Vec3::new(3.0, 2.0, 1.0)).length() < 1e-6);
        assert!((pose.forward() - rotation * Vec3::NEG_Z).length() < 1e-5);
        assert_exact_eq!(pose.fov_deg, 55.0);
    }

    #[test]
    fn blend_ends_and_midpoint() {
        let a = CameraPose { position: Vec3::ZERO, rotation: Quat::IDENTITY, fov_deg: 50.0, focus_distance_m: 2.0 };
        let b = CameraPose {
            position: Vec3::new(4.0, 0.0, 0.0),
            rotation: view_rotation(FRAC_PI_2, 0.0, 0.0),
            fov_deg: 70.0,
            focus_distance_m: 4.0,
        };
        assert_eq!(blend_poses(&a, &b, 0.0, Ease::CubicInOut).position, a.position);
        let end = blend_poses(&a, &b, 1.0, Ease::CubicInOut);
        assert!((end.position - b.position).length() < 1e-6 && end.rotation.angle_between(b.rotation) < 1e-4);
        let mid = blend_poses(&a, &b, 0.5, Ease::Linear);
        assert!((mid.position.x - 2.0).abs() < 1e-5 && (mid.fov_deg - 60.0).abs() < 1e-4);
        assert!((mid.rotation.angle_between(a.rotation) - FRAC_PI_4).abs() < 1e-4);
        // Past the ends it clamps.
        assert_eq!(blend_poses(&a, &b, 3.0, Ease::Linear).position, end.position);
    }

    #[test]
    fn blend_takes_the_short_way() {
        let a = CameraPose { rotation: Quat::IDENTITY, ..default() };
        let b = CameraPose { rotation: -view_rotation(0.2, 0.0, 0.0), ..default() };
        let mid = blend_poses(&a, &b, 0.5, Ease::Linear);
        assert!(mid.rotation.angle_between(Quat::IDENTITY) < 0.11);
    }

    proptest! {
        #[test]
        fn frame_distance_is_the_boom(yaw in -10.0f32..10.0, pitch in -1.5f32..1.5, distance in 0.0f32..20.0, shoulder in -1.0f32..1.0) {
            let frame = RigFrame { pivot: Vec3::new(1.0, 2.0, 3.0), yaw, pitch, distance_m: distance, shoulder_m: shoulder, ..default() };
            let pose = frame.compose();
            prop_assert!(pose.is_finite());
            prop_assert!(((pose.position - frame.camera_position_at(0.0)).length() - distance).abs() < 1e-3);
        }

        #[test]
        fn blends_are_continuous(t in 0.0f32..1.0, yaw in -3.0f32..3.0) {
            let a = CameraPose::default();
            let b = CameraPose { position: Vec3::new(5.0, 1.0, -2.0), rotation: view_rotation(yaw, 0.3, 0.0), fov_deg: 75.0, focus_distance_m: 6.0 };
            let step = 1.0 / 120.0;
            let p0 = blend_poses(&a, &b, t, Ease::CubicInOut);
            let p1 = blend_poses(&a, &b, t + step, Ease::CubicInOut);
            prop_assert!(p0.is_finite() && p1.is_finite());
            // Cubic in-out has a peak slope of 3 (12 t^2 at t = 0.5): one 120 Hz step moves at most 3 / 120
            // of the way.
            let max_move = (b.position - a.position).length() * 3.0 * step + 1e-4;
            prop_assert!((p1.position - p0.position).length() <= max_move);
            prop_assert!(p1.rotation.angle_between(p0.rotation) <= PI * 3.0 * step + 1e-3);
        }
    }
}
