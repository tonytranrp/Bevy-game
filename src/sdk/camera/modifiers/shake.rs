//! Shake and impulses (REAL): trauma-based shake (offset = max x trauma^2 x smooth noise, trauma decays
//! linearly to zero) and one-shot impulse kicks (decay with a half-life). Both are scaled by the comfort
//! shake strength (0 with reduce motion). Pure; applied after the brain (`CameraSet::Effects`).

use bevy::prelude::*;

use crate::sdk::camera::config::ShakeTuning;
use crate::utils::math::noise::{Fbm, NoiseParams};

/// Noise seeds of the six shake channels (yaw, pitch, roll, x, y, z).
const CHANNEL_SEEDS: [i32; 6] = [101, 202, 303, 404, 505, 606];

/// Shake state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShakeState {
    /// 0..=1.
    pub trauma: f32,
    /// Noise time (s).
    pub time_s: f32,
    /// Current impulse kick (radians: x = yaw, y = pitch).
    pub impulse: Vec2,
}

impl ShakeState {
    /// Adds trauma (clamped to 0..=1).
    pub fn add_trauma(&mut self, amount: f32) {
        if amount.is_finite() {
            self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
        }
    }

    /// Adds an impulse kick (radians).
    pub fn add_impulse(&mut self, kick: Vec2) {
        if kick.is_finite() {
            self.impulse += kick;
        }
    }

    /// One frame: decays trauma and impulse, returns the rotation and translation offsets scaled by
    /// `strength` (0..=1).
    pub fn step(&mut self, dt: f32, tuning: &ShakeTuning, strength: f32) -> (Quat, Vec3) {
        let dt = dt.max(0.0);
        self.time_s += dt;
        self.trauma = (self.trauma - tuning.decay_per_s * dt).max(0.0);
        if tuning.impulse_half_life_s > 0.0 {
            self.impulse *= 0.5f32.powf(dt / tuning.impulse_half_life_s);
        } else {
            self.impulse = Vec2::ZERO;
        }
        if self.impulse.length() < 1e-5 {
            self.impulse = Vec2::ZERO;
        }
        let strength = strength.clamp(0.0, 1.0);
        let shake = self.trauma * self.trauma * strength;
        let n =
            |seed: i32| Fbm::new(NoiseParams::new(seed, tuning.frequency_hz).with_octaves(2)).sample(self.time_s, 0.0);
        let [s0, s1, s2, s3, s4, s5] = CHANNEL_SEEDS;
        let angle = tuning.max_angle_deg.to_radians() * shake;
        let yaw = angle * n(s0) + self.impulse.x * strength;
        let pitch = angle * n(s1) + self.impulse.y * strength;
        let roll = angle * n(s2);
        let offset = Vec3::new(n(s3), n(s4), n(s5)) * tuning.max_offset_m * shake;
        (Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll), offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::camera::config::CameraTuning;
    use crate::utils::testing::assert_exact_eq;

    fn tuning() -> ShakeTuning {
        CameraTuning::fallback().shake
    }

    #[test]
    fn shake_decays_to_zero() {
        let t = tuning();
        let mut shake = ShakeState::default();
        shake.add_trauma(0.8);
        let mut biggest: f32 = 0.0;
        let mut last = (Quat::IDENTITY, Vec3::ZERO);
        for _ in 0..240 {
            last = shake.step(1.0 / 60.0, &t, 1.0);
            biggest = biggest.max(last.0.angle_between(Quat::IDENTITY));
            assert!(last.0.angle_between(Quat::IDENTITY) <= t.max_angle_deg.to_radians() * 1.8 + 1e-4, "bounded");
            assert!(last.1.length() <= t.max_offset_m * 1.8 + 1e-5);
        }
        assert!(biggest > 0.0, "it shook");
        assert_exact_eq!(shake.trauma, 0.0);
        assert!(last.0.angle_between(Quat::IDENTITY) < 1e-6 && last.1 == Vec3::ZERO);
    }

    #[test]
    fn strength_scales_and_zero_turns_it_off() {
        let t = tuning();
        let mut a = ShakeState::default();
        a.add_trauma(1.0);
        a.add_impulse(Vec2::new(0.05, 0.0));
        let mut b = a;
        let (full, _) = a.step(0.016, &t, 1.0);
        let (off, offset) = b.step(0.016, &t, 0.0);
        assert!(full.angle_between(Quat::IDENTITY) > 0.0);
        assert_exact_eq!(off.angle_between(Quat::IDENTITY), 0.0);
        assert_eq!(offset, Vec3::ZERO);
    }

    #[test]
    fn impulse_kicks_and_returns() {
        let t = tuning();
        let mut shake = ShakeState::default();
        shake.add_impulse(Vec2::new(0.1, -0.05));
        let (first, _) = shake.step(0.0, &t, 1.0);
        assert!((first.angle_between(Quat::IDENTITY) - Vec2::new(0.1, -0.05).length()).abs() < 1e-3);
        for _ in 0..120 {
            shake.step(1.0 / 60.0, &t, 1.0);
        }
        assert_eq!(shake.impulse, Vec2::ZERO);
        shake.add_trauma(f32::NAN);
        shake.add_trauma(5.0);
        assert_exact_eq!(shake.trauma, 1.0);
        shake.add_impulse(Vec2::splat(f32::INFINITY));
        assert_eq!(shake.impulse, Vec2::ZERO);
    }

    #[test]
    fn same_time_same_shake() {
        let t = tuning();
        let mut a = ShakeState { trauma: 0.5, ..default() };
        let mut b = a;
        assert_eq!(a.step(0.3, &t, 0.7), b.step(0.3, &t, 0.7));
    }
}
