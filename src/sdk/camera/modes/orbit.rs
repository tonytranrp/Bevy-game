//! `ThirdPersonOrbit` (REAL): the default camera. Orbits a pivot above the target's shoulders; look
//! input turns yaw/pitch (pitch limited), zoom changes the boom length (min..max), the shoulder offset is
//! left / right / centre, and after `recenter_after_s` without look input while the target walks roughly
//! forward (within `recenter_max_input_deg` of straight ahead) the camera swings behind it (if
//! auto-recenter is on), at most `recenter_max_rate_deg_s`. Sideways or backward walking never triggers
//! it: the walk input is camera-relative and the body turns toward it, so a swing there would chase its
//! own tail. The Recenter action swings at once and ends within `recenter_done_deg`.

use bevy::prelude::*;

use super::{ModeOutput, ViewPrefs};
use crate::sdk::camera::config::OrbitTuning;
use crate::sdk::camera::input::RigInput;
use crate::sdk::camera::modifiers::smoothing::AngleSpring;
use crate::sdk::camera::pose::{RigFrame, angle_delta, wrap_angle};

/// Which side the camera looks over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize, Reflect)]
pub enum ShoulderSide {
    Left,
    Centre,
    #[default]
    Right,
}

impl ShoulderSide {
    /// -1, 0 or +1 (multiplies the offset).
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Centre => 0.0,
            Self::Right => 1.0,
        }
    }

    /// The `SwitchShoulder` action: right -> left -> centre -> right.
    pub fn next(self) -> Self {
        match self {
            Self::Right => Self::Left,
            Self::Left => Self::Centre,
            Self::Centre => Self::Right,
        }
    }
}

/// Orbit state (persistent between frames).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitState {
    /// Radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Wanted boom length (m), before collision.
    pub distance_m: f32,
    pub shoulder: ShoulderSide,
    /// Seconds since the last look input.
    pub idle_s: f32,
    /// Swinging behind the target (Recenter pressed, or auto-recenter).
    pub recentering: bool,
    recenter_spring: AngleSpring,
    /// Current recenter swing speed (rad/s), ramped by `recenter_max_accel_deg_s2`.
    recenter_rate: f32,
}

/// Pure: true if the walk input (camera frame, y = forward) points within `max_deg` of straight ahead.
pub fn walking_forward(move_input: Vec2, max_deg: f32) -> bool {
    move_input.y > 0.0 && move_input.is_finite() && move_input.x.atan2(move_input.y).abs() <= max_deg.to_radians()
}

impl OrbitState {
    /// A new orbit behind a target facing `yaw`, with the view pitch `pitch` (radians; see
    /// `orbit.start_pitch_deg`).
    pub fn new(yaw: f32, pitch: f32, distance_m: f32, shoulder: ShoulderSide) -> Self {
        Self {
            yaw: wrap_angle(yaw),
            pitch,
            distance_m,
            shoulder,
            idle_s: 0.0,
            recentering: false,
            recenter_spring: AngleSpring::at(yaw),
            recenter_rate: 0.0,
        }
    }

    /// Takes over the view direction of the previous camera (blends from aim back to orbit keep the
    /// direction the player was looking).
    pub fn take_view(&mut self, yaw: f32, pitch: f32, tuning: &OrbitTuning) {
        self.yaw = wrap_angle(yaw);
        self.pitch = pitch.clamp(tuning.pitch_deg.min.to_radians(), tuning.pitch_deg.max.to_radians());
        self.recentering = false;
    }

    /// Pure apart from `self`: one frame.
    pub fn solve(&mut self, input: &RigInput, tuning: &OrbitTuning, prefs: ViewPrefs) -> ModeOutput {
        let dt = input.dt;
        // Zoom: steps -> metres, kept in range.
        self.distance_m =
            (self.distance_m - input.zoom * tuning.zoom_step_m).clamp(tuning.distance_m.min, tuning.distance_m.max);
        if !self.distance_m.is_finite() {
            self.distance_m = tuning.distance_m.default;
        }
        if input.switch_shoulder {
            self.shoulder = self.shoulder.next();
        }

        let looking = input.look != Vec2::ZERO;
        if looking {
            self.idle_s = 0.0;
            self.recentering = false;
            self.recenter_rate = 0.0;
            self.yaw = wrap_angle(self.yaw - input.look.x);
            self.pitch -= input.look.y;
        } else {
            self.idle_s += dt;
        }
        let pitch_min = tuning.pitch_deg.min.to_radians();
        let pitch_max = tuning.pitch_deg.max.to_radians();
        self.pitch = self.pitch.clamp(pitch_min, pitch_max);

        let auto = prefs.auto_recenter
            && input.movement.is_moving()
            && self.idle_s >= tuning.recenter_after_s
            && walking_forward(input.move_input, tuning.recenter_max_input_deg);
        if input.recenter || (auto && !self.recentering) {
            self.recentering = true;
            self.recenter_spring = AngleSpring::at(self.yaw);
            self.recenter_rate = 0.0;
        }
        if self.recentering {
            let behind = input.target_yaw();
            let before = self.yaw;
            let sprung = self.recenter_spring.step(behind, tuning.recenter_half_life_s, dt);
            let max_step = tuning.recenter_max_rate_deg_s.to_radians() * dt;
            let step = angle_delta(before, sprung).clamp(-max_step, max_step);
            // Comfort (02 s3.2): the swing's speed changes by at most the max acceleration, so it eases in from
            // rest instead of jumping to the rate cap.
            let wanted_rate = if dt > 0.0 { step / dt } else { 0.0 };
            let max_change = tuning.recenter_max_accel_deg_s2.to_radians() * dt;
            self.recenter_rate += (wanted_rate - self.recenter_rate).clamp(-max_change, max_change);
            self.yaw = wrap_angle(before + self.recenter_rate * dt);
            self.recenter_spring.0.value = self.yaw;
            // Done within the tolerance (auto-recenter starts again next frame while its condition holds).
            if angle_delta(self.yaw, behind).abs() <= tuning.recenter_done_deg.to_radians() {
                self.recentering = false;
                self.recenter_rate = 0.0;
            }
        }

        let frame = RigFrame {
            pivot: input.target.translation + Vec3::Y * tuning.pivot_height_m,
            yaw: self.yaw,
            pitch: self.pitch,
            roll: 0.0,
            distance_m: self.distance_m,
            shoulder_m: self.shoulder.sign() * tuning.shoulder_offset_m,
            fov_deg: prefs.fov_deg,
        };
        ModeOutput { frame, smoothed: true, collides: true }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::sdk::camera::config::CameraTuning;
    use crate::sdk::camera::input::MovementState;
    use crate::utils::testing::assert_exact_eq;

    fn tuning() -> OrbitTuning {
        CameraTuning::fallback().orbit
    }

    fn prefs() -> ViewPrefs {
        ViewPrefs { fov_deg: 60.0, smooth_look: true, auto_recenter: true }
    }

    #[test]
    fn look_zoom_and_limits() {
        let t = tuning();
        let mut orbit = OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right);
        let out = orbit.solve(&RigInput { look: Vec2::new(0.1, 0.0), dt: 0.016, ..default() }, &t, prefs());
        assert!((orbit.yaw + 0.1).abs() < 1e-6, "mouse right turns right (yaw down)");
        assert!((out.frame.pivot.y - t.pivot_height_m).abs() < 1e-6);
        assert!((out.frame.shoulder_m - t.shoulder_offset_m).abs() < 1e-6);
        // Pitch stops at the limits.
        orbit.solve(&RigInput { look: Vec2::new(0.0, 10.0), dt: 0.016, ..default() }, &t, prefs());
        assert!((orbit.pitch - t.pitch_deg.min.to_radians()).abs() < 1e-6);
        orbit.solve(&RigInput { look: Vec2::new(0.0, -10.0), dt: 0.016, ..default() }, &t, prefs());
        assert!((orbit.pitch - t.pitch_deg.max.to_radians()).abs() < 1e-6);
        // Zoom in to the minimum, out to the maximum.
        orbit.solve(&RigInput { zoom: 100.0, ..default() }, &t, prefs());
        assert_exact_eq!(orbit.distance_m, t.distance_m.min);
        orbit.solve(&RigInput { zoom: -100.0, ..default() }, &t, prefs());
        assert_exact_eq!(orbit.distance_m, t.distance_m.max);
        orbit.solve(&RigInput { zoom: 1.0, ..default() }, &t, prefs());
        assert!((orbit.distance_m - (t.distance_m.max - t.zoom_step_m)).abs() < 1e-6, "one step = zoom_step_m");
    }

    #[test]
    fn shoulder_cycles() {
        let mut orbit = OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right);
        let t = tuning();
        let switch = RigInput { switch_shoulder: true, ..default() };
        assert!(orbit.solve(&switch, &t, prefs()).frame.shoulder_m < 0.0, "left");
        assert_exact_eq!(orbit.solve(&switch, &t, prefs()).frame.shoulder_m, 0.0);
        assert!(orbit.solve(&switch, &t, prefs()).frame.shoulder_m > 0.0);
    }

    #[test]
    fn auto_recenter_swings_behind_a_moving_target_only_after_the_delay() {
        let t = tuning();
        let mut orbit = OrbitState::new(1.5, -0.2, 3.5, ShoulderSide::Right);
        let walking = RigInput { movement: MovementState::Walk, move_input: Vec2::Y, dt: 0.1, ..default() };
        // Target faces yaw 0. Before the delay nothing happens.
        let steps_before = crate::utils::math::cast::f32_to_u32_saturating(t.recenter_after_s / 0.1) - 1;
        for _ in 0..steps_before {
            orbit.solve(&walking, &t, prefs());
        }
        assert!((orbit.yaw - 1.5).abs() < 1e-6);
        for _ in 0..60 {
            orbit.solve(&walking, &t, prefs());
        }
        assert!(orbit.yaw.abs() < 0.02, "behind the target: {}", orbit.yaw);
        // Turned off: never.
        let mut off = OrbitState::new(1.5, -0.2, 3.5, ShoulderSide::Right);
        let no_auto = ViewPrefs { auto_recenter: false, ..prefs() };
        for _ in 0..100 {
            off.solve(&walking, &t, no_auto);
        }
        assert!((off.yaw - 1.5).abs() < 1e-5);
        // Idle target: no auto swing, but the action works.
        let mut idle = OrbitState::new(1.5, -0.2, 3.5, ShoulderSide::Right);
        for _ in 0..100 {
            idle.solve(&RigInput { dt: 0.1, ..default() }, &t, prefs());
        }
        assert!((idle.yaw - 1.5).abs() < 1e-5);
        idle.solve(&RigInput { recenter: true, dt: 0.1, ..default() }, &t, prefs());
        for _ in 0..60 {
            idle.solve(&RigInput { dt: 0.1, ..default() }, &t, prefs());
        }
        assert!(idle.yaw.abs() < 0.01 && !idle.recentering);
        // Look input cancels a swing.
        idle.solve(&RigInput { recenter: true, dt: 0.1, ..default() }, &t, prefs());
        idle.solve(&RigInput { look: Vec2::X * 0.01, dt: 0.1, ..default() }, &t, prefs());
        assert!(!idle.recentering);
    }

    #[test]
    fn auto_recenter_only_for_forward_walking_and_rate_limited() {
        let t = tuning();
        assert!(walking_forward(Vec2::Y, 30.0));
        assert!(walking_forward(Vec2::new(0.4, 1.0), 30.0), "about 22 degrees");
        assert!(!walking_forward(Vec2::new(1.0, 1.0), 30.0), "45 degrees");
        assert!(
            !walking_forward(Vec2::X, 30.0)
                && !walking_forward(Vec2::NEG_Y, 30.0)
                && !walking_forward(Vec2::ZERO, 30.0)
        );
        assert!(!walking_forward(Vec2::splat(f32::NAN), 30.0));
        // Walking sideways with the body turned to its walk direction: the camera never swings (no spin).
        let mut orbit = OrbitState::new(0.0, -0.2, 3.5, ShoulderSide::Right);
        let sideways = RigInput {
            movement: MovementState::Walk,
            move_input: Vec2::X,
            target: Transform::from_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
            dt: 0.1,
            ..default()
        };
        for _ in 0..100 {
            orbit.solve(&sideways, &t, prefs());
        }
        assert!(orbit.yaw.abs() < 1e-6, "{}", orbit.yaw);
        // A manual recenter turns no faster than the limit and ends within the tolerance while walking.
        let mut swing = OrbitState::new(1.5, -0.2, 3.5, ShoulderSide::Right);
        let mut last = swing.yaw;
        swing.solve(
            &RigInput { recenter: true, movement: MovementState::Walk, move_input: Vec2::Y, dt: 0.1, ..default() },
            &t,
            prefs(),
        );
        for _ in 0..80 {
            let step = (swing.yaw - last).abs();
            assert!(step <= t.recenter_max_rate_deg_s.to_radians() * 0.1 + 1e-5, "{step}");
            last = swing.yaw;
            swing.solve(
                &RigInput { movement: MovementState::Walk, move_input: Vec2::Y, dt: 0.1, ..default() },
                &t,
                prefs(),
            );
        }
        assert!(swing.yaw.abs() <= t.recenter_done_deg.to_radians() + 1e-4);
    }

    proptest! {
        #[test]
        fn always_in_limits_and_finite(
            looks in proptest::collection::vec((-1.0f32..1.0, -1.0f32..1.0, -20.0f32..20.0), 1..40),
            x in -500.0f32..500.0, z in -500.0f32..500.0,
        ) {
            let t = tuning();
            let mut orbit = OrbitState::new(0.0, -0.2, t.distance_m.default, ShoulderSide::Right);
            for (lx, ly, zoom) in looks {
                let input = RigInput { look: Vec2::new(lx, ly), zoom, target: Transform::from_xyz(x, 10.0, z), dt: 0.016, movement: MovementState::Walk, ..default() };
                let out = orbit.solve(&input, &t, prefs());
                prop_assert!(out.frame.is_finite() && out.frame.compose().is_finite());
                prop_assert!(orbit.pitch >= t.pitch_deg.min.to_radians() - 1e-6 && orbit.pitch <= t.pitch_deg.max.to_radians() + 1e-6);
                prop_assert!(out.frame.distance_m >= t.distance_m.min && out.frame.distance_m <= t.distance_m.max);
            }
        }

        #[test]
        fn same_input_same_pose(lx in -1.0f32..1.0, ly in -1.0f32..1.0, zoom in -3.0f32..3.0) {
            let t = tuning();
            let input = RigInput { look: Vec2::new(lx, ly), zoom, dt: 0.016, ..default() };
            let mut a = OrbitState::new(0.3, -0.2, 3.5, ShoulderSide::Left);
            let mut b = a;
            prop_assert_eq!(a.solve(&input, &t, prefs()).frame, b.solve(&input, &t, prefs()).frame);
        }
    }
}
