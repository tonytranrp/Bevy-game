//! Follow smoothing: critically damped springs on the pivot, yaw/pitch and boom length, each with its
//! own half-life (`orbit.smoothing` in `camera.ron`), plus a dead zone on the pivot.
//!
//! The spring is the exact critically damped solution (no overshoot from rest, frame-rate
//! independent), with the usual game "half-life" parameter (damping 4 ln2 / h, D. Holden's spring
//! roll-call): from rest about 60 % of the distance is left after one half-life, 6 % after three.
//! A half-life of 0 snaps.

use bevy::prelude::*;

use crate::sdk::camera::config::SmoothingTuning;
use crate::sdk::camera::pose::{RigFrame, angle_delta, wrap_angle};

/// ln(2): the damping that halves the distance every half-life.
const LN_2: f32 = std::f32::consts::LN_2;

/// Damping factor `y` of the critically damped spring with this half-life.
fn damping(half_life_s: f32) -> f32 {
    2.0 * LN_2 / half_life_s
}

/// A critically damped spring on one number.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpringF32 {
    pub value: f32,
    pub velocity: f32,
}

impl SpringF32 {
    /// At rest on `value`.
    pub fn at(value: f32) -> Self {
        Self { value, velocity: 0.0 }
    }

    /// Moves toward `goal` for `dt` seconds. Half-life <= 0 (or not finite) snaps to the goal.
    pub fn step(&mut self, goal: f32, half_life_s: f32, dt: f32) -> f32 {
        if !(half_life_s.is_finite() && half_life_s > 0.0) {
            *self = Self::at(goal);
            return goal;
        }
        let dt = dt.max(0.0);
        let y = damping(half_life_s);
        let j0 = self.value - goal;
        let j1 = self.velocity + j0 * y;
        let e = (-y * dt).exp();
        self.value = e * (j0 + j1 * dt) + goal;
        self.velocity = e * (self.velocity - j1 * y * dt);
        if !self.value.is_finite() || !self.velocity.is_finite() {
            *self = Self::at(goal);
        }
        self.value
    }
}

/// Three springs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpringVec3 {
    pub x: SpringF32,
    pub y: SpringF32,
    pub z: SpringF32,
}

impl SpringVec3 {
    pub fn at(value: Vec3) -> Self {
        Self { x: SpringF32::at(value.x), y: SpringF32::at(value.y), z: SpringF32::at(value.z) }
    }

    /// Moves toward `goal`: x and z with `horizontal_half_life_s`, y with `vertical_half_life_s`.
    pub fn step(&mut self, goal: Vec3, horizontal_half_life_s: f32, vertical_half_life_s: f32, dt: f32) -> Vec3 {
        Vec3::new(
            self.x.step(goal.x, horizontal_half_life_s, dt),
            self.y.step(goal.y, vertical_half_life_s, dt),
            self.z.step(goal.z, horizontal_half_life_s, dt),
        )
    }
}

/// A spring on an angle (radians) that always takes the short way round.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AngleSpring(pub SpringF32);

impl AngleSpring {
    pub fn at(angle: f32) -> Self {
        Self(SpringF32::at(wrap_angle(angle)))
    }

    pub fn step(&mut self, goal: f32, half_life_s: f32, dt: f32) -> f32 {
        let near_goal = self.0.value + angle_delta(self.0.value, goal);
        let value = self.0.step(near_goal, half_life_s, dt);
        self.0.value = wrap_angle(value);
        self.0.value
    }
}

/// Pure: the dead-zone goal. The held goal only follows `wanted` once it is more than `dead_zone_m` away,
/// and then trails it by exactly `dead_zone_m`.
pub fn dead_zone_goal(held: Vec3, wanted: Vec3, dead_zone_m: f32) -> Vec3 {
    let offset = wanted - held;
    let distance = offset.length();
    if !(dead_zone_m.is_finite() && dead_zone_m > 0.0 && distance.is_finite()) {
        return wanted;
    }
    if distance <= dead_zone_m { held } else { wanted - offset / distance * dead_zone_m }
}

/// The smoothing state of one virtual camera.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FollowSmoothing {
    pub pivot: SpringVec3,
    pub held_pivot: Vec3,
    pub yaw: AngleSpring,
    pub pitch: SpringF32,
    pub distance: SpringF32,
    /// False until the first frame (or after a cut): the next step snaps.
    pub initialized: bool,
}

impl FollowSmoothing {
    /// Snaps every spring onto `frame` (cuts, first frame, teleports).
    pub fn reset(&mut self, frame: &RigFrame) {
        *self = Self {
            pivot: SpringVec3::at(frame.pivot),
            held_pivot: frame.pivot,
            yaw: AngleSpring::at(frame.yaw),
            pitch: SpringF32::at(frame.pitch),
            distance: SpringF32::at(frame.distance_m),
            initialized: true,
        };
    }

    /// Pure apart from `self`: the smoothed frame. `smooth_rotation` off (look smoothing setting)
    /// makes the view follow the input exactly; the pivot and boom still ease.
    pub fn smooth(&mut self, wanted: &RigFrame, tuning: &SmoothingTuning, smooth_rotation: bool, dt: f32) -> RigFrame {
        if !self.initialized {
            self.reset(wanted);
            return *wanted;
        }
        self.held_pivot = dead_zone_goal(self.held_pivot, wanted.pivot, tuning.dead_zone_m);
        let pivot = self.pivot.step(self.held_pivot, tuning.position_half_life_s, tuning.vertical_half_life_s, dt);
        let rotation_half_life = if smooth_rotation { tuning.rotation_half_life_s } else { 0.0 };
        let yaw = self.yaw.step(wanted.yaw, rotation_half_life, dt);
        let pitch = self.pitch.step(wanted.pitch, rotation_half_life, dt);
        let distance_m = self.distance.step(wanted.distance_m, tuning.distance_half_life_s, dt);
        RigFrame { pivot, yaw, pitch, distance_m, ..*wanted }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use proptest::prelude::*;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn half_life_halves_the_distance_from_rest() {
        // The exact critically damped solution from rest: (1 + y t) e^(-y t). After one "half-life" as
        // defined by the damping 2 ln2 / h, a resting spring has (1 + 2 ln2) / 4 = 0.5966 of the way left.
        let mut spring = SpringF32::at(0.0);
        let mut left = 0.0;
        for _ in 0..100 {
            left = 10.0 - spring.step(10.0, 1.0, 0.01);
        }
        let expected = 10.0 * (1.0 + 2.0 * LN_2) * 0.25;
        assert!((left - expected).abs() < 1e-3, "{left} vs {expected}");
    }

    #[test]
    fn frame_rate_independent() {
        let mut fast = SpringF32::at(0.0);
        let mut slow = SpringF32::at(0.0);
        for _ in 0..120 {
            fast.step(5.0, 0.2, 1.0 / 120.0);
        }
        for _ in 0..30 {
            slow.step(5.0, 0.2, 1.0 / 30.0);
        }
        assert!((fast.value - slow.value).abs() < 1e-4, "{} vs {}", fast.value, slow.value);
    }

    #[test]
    fn zero_half_life_snaps_and_bad_input_recovers() {
        let mut spring = SpringF32 { value: 1.0, velocity: 3.0 };
        assert_exact_eq!(spring.step(4.0, 0.0, 0.016), 4.0);
        assert_exact_eq!(spring.velocity, 0.0);
        let mut spring = SpringF32::at(1.0);
        assert_exact_eq!(spring.step(2.0, f32::NAN, 0.1), 2.0);
        let mut spring = SpringF32::at(1.0);
        assert_exact_eq!(spring.step(2.0, 0.1, 0.0), 1.0, "no time, no move");
    }

    #[test]
    fn angle_spring_crosses_the_seam_the_short_way() {
        let mut spring = AngleSpring::at(PI - 0.05);
        let value = spring.step(-PI + 0.05, 0.05, 0.02);
        // It moves forward through PI, never back through 0.
        assert!(value.abs() > 3.0, "{value}");
    }

    #[test]
    fn dead_zone() {
        assert_eq!(dead_zone_goal(Vec3::ZERO, Vec3::new(0.01, 0.0, 0.0), 0.02), Vec3::ZERO);
        let goal = dead_zone_goal(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.02);
        assert!((goal.x - 0.98).abs() < 1e-6);
        assert_eq!(dead_zone_goal(Vec3::ZERO, Vec3::X, 0.0), Vec3::X);
    }

    #[test]
    fn first_step_and_reset_snap() {
        let tuning = SmoothingTuning {
            position_half_life_s: 0.1,
            rotation_half_life_s: 0.1,
            vertical_half_life_s: 0.1,
            distance_half_life_s: 0.1,
            dead_zone_m: 0.0,
        };
        let mut smoothing = FollowSmoothing::default();
        let wanted = RigFrame { pivot: Vec3::new(5.0, 1.0, 2.0), yaw: 1.0, distance_m: 3.0, ..default() };
        assert_eq!(smoothing.smooth(&wanted, &tuning, true, 0.016), wanted);
        let moved = RigFrame { pivot: Vec3::new(9.0, 1.0, 2.0), ..wanted };
        let lagged = smoothing.smooth(&moved, &tuning, true, 0.016);
        assert!(lagged.pivot.x > 5.0 && lagged.pivot.x < 9.0, "lags behind");
        smoothing.reset(&moved);
        assert_eq!(smoothing.smooth(&moved, &tuning, true, 0.016).pivot, moved.pivot);
        // Look smoothing off: rotation follows exactly.
        let turned = RigFrame { yaw: 2.0, ..moved };
        assert!((smoothing.smooth(&turned, &tuning, false, 0.016).yaw - 2.0).abs() < 1e-5);
    }

    proptest! {
        #[test]
        fn spring_never_overshoots_from_rest(start in -100.0f32..100.0, goal in -100.0f32..100.0, half in 0.01f32..2.0, dt in 0.0f32..0.2) {
            let mut spring = SpringF32::at(start);
            for _ in 0..50 {
                let v = spring.step(goal, half, dt);
                prop_assert!(v.is_finite());
                prop_assert!(v >= start.min(goal) - 1e-3 && v <= start.max(goal) + 1e-3);
            }
        }
    }
}
