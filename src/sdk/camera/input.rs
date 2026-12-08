//! [`RigInput`]: everything a camera mode may read this frame, collected once per frame on the brain
//! entity by `logic/camera` (from the player's intents and transform). Modes read only this, never the
//! ECS, which is what makes them pure and replayable (golden tests record a `RigInput` sequence).

use bevy::prelude::*;

/// What the followed target is doing (from the movement mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MovementState {
    #[default]
    Idle,
    Walk,
    Sprint,
    /// Falling or jumping.
    Air,
    /// Climbing / parkour (traversal mode, Phase 2).
    Climb,
}

impl MovementState {
    /// Moving on its own (recentering only swings while the target moves).
    pub fn is_moving(self) -> bool {
        !matches!(self, Self::Idle)
    }
}

/// One frame of camera input.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct RigInput {
    /// Look change this frame (radians, sensitivity and inversion applied): x = yaw (+ turns right),
    /// y = pitch (+ looks down).
    pub look: Vec2,
    /// Zoom steps this frame (> 0 = closer).
    pub zoom: f32,
    /// Walk input in the camera's frame (x = right, y = forward), used by the dev free camera.
    pub move_input: Vec2,
    /// The followed target (feet position, body rotation).
    pub target: Transform,
    /// Its velocity (m/s).
    pub target_velocity: Vec3,
    pub movement: MovementState,
    /// Held: move fast (dev free camera, FOV kick).
    pub sprint: bool,
    /// Pressed this frame: swing behind the target.
    pub recenter: bool,
    /// Pressed this frame: change shoulder side.
    pub switch_shoulder: bool,
    /// Wind speed at the camera (m/s; wind sway, Phase 2).
    pub wind_speed_mps: f32,
    /// Seconds since the last frame (virtual time: zero while paused).
    pub dt: f32,
}

impl Default for RigInput {
    fn default() -> Self {
        Self {
            look: Vec2::ZERO,
            zoom: 0.0,
            move_input: Vec2::ZERO,
            target: Transform::IDENTITY,
            target_velocity: Vec3::ZERO,
            movement: MovementState::Idle,
            sprint: false,
            recenter: false,
            switch_shoulder: false,
            wind_speed_mps: 0.0,
            dt: 0.0,
        }
    }
}

impl RigInput {
    /// The target's heading (yaw, radians, 0 = north) from its rotation.
    pub fn target_yaw(&self) -> f32 {
        crate::sdk::camera::pose::yaw_pitch_of(self.target.rotation * Vec3::NEG_Z).0
    }

    /// The input with every number made safe: non-finite values become zero / identity, `dt` is clamped
    /// to `0..=max_dt` (a long stall must not produce one violent camera jump).
    pub fn sanitized(mut self, max_dt: f32) -> Self {
        let finite2 = |v: Vec2| if v.is_finite() { v } else { Vec2::ZERO };
        self.look = finite2(self.look);
        self.move_input = finite2(self.move_input).clamp_length_max(1.0);
        if !self.zoom.is_finite() {
            self.zoom = 0.0;
        }
        if !(self.target.translation.is_finite() && self.target.rotation.is_finite()) {
            self.target = Transform::IDENTITY;
        }
        self.target.rotation = self.target.rotation.normalize();
        if !self.target_velocity.is_finite() {
            self.target_velocity = Vec3::ZERO;
        }
        if !self.wind_speed_mps.is_finite() {
            self.wind_speed_mps = 0.0;
        }
        self.dt = if self.dt.is_finite() { self.dt.clamp(0.0, max_dt.max(0.0)) } else { 0.0 };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn sanitize_removes_bad_numbers() {
        let input = RigInput {
            look: Vec2::new(f32::NAN, 1.0),
            zoom: f32::INFINITY,
            move_input: Vec2::new(3.0, 4.0),
            target: Transform::from_xyz(f32::NAN, 0.0, 0.0),
            target_velocity: Vec3::splat(f32::INFINITY),
            dt: 5.0,
            ..default()
        }
        .sanitized(0.1);
        assert_eq!(input.look, Vec2::ZERO);
        assert_exact_eq!(input.zoom, 0.0);
        assert!((input.move_input.length() - 1.0).abs() < 1e-6);
        assert_eq!(input.target, Transform::IDENTITY);
        assert_eq!(input.target_velocity, Vec3::ZERO);
        assert_exact_eq!(input.dt, 0.1);
        assert_exact_eq!(RigInput { dt: -1.0, ..default() }.sanitized(0.1).dt, 0.0);
    }

    #[test]
    fn target_yaw_and_moving() {
        let input = RigInput { target: Transform::from_rotation(Quat::from_rotation_y(0.7)), ..default() };
        assert!((input.target_yaw() - 0.7).abs() < 1e-5);
        assert!(!MovementState::Idle.is_moving() && MovementState::Sprint.is_moving());
    }
}
