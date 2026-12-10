//! FOV kick (REAL): a small FOV widening while sprinting (`fov.sprint_kick_deg`), eased in and out with
//! a spring. Off with the "FOV effects" comfort setting or reduce motion.

use super::smoothing::SpringF32;
use crate::sdk::camera::config::FovTuning;

/// FOV kick state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FovKick {
    pub spring: SpringF32,
}

impl FovKick {
    /// One frame: the extra FOV (degrees), times `scale` (comfort: 0 = off, 1 = full).
    pub fn step(&mut self, sprinting: bool, scale: f32, tuning: &FovTuning, dt: f32) -> f32 {
        let scale = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 0.0 };
        if scale <= 0.0 {
            // Switching the comfort setting off removes the kick at once.
            self.spring = SpringF32::at(0.0);
            return 0.0;
        }
        let goal = if sprinting { tuning.sprint_kick_deg * scale } else { 0.0 };
        // Widening eases in at `kick_half_life_s`, narrowing back at the slower `kick_fall_half_life_s`.
        let half_life = if goal >= self.spring.value { tuning.kick_half_life_s } else { tuning.kick_fall_half_life_s };
        self.spring.step(goal, half_life, dt)
    }
}

/// Pure: the final FOV: base + kick, kept in a sane lens range (1..=170 degrees).
pub fn final_fov(base_deg: f32, kick_deg: f32) -> f32 {
    let fov = base_deg + kick_deg;
    if fov.is_finite() { fov.clamp(1.0, 170.0) } else { 60.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::camera::config::CameraTuning;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn widens_while_sprinting_and_comes_back() {
        let t = CameraTuning::fallback().fov;
        let mut kick = FovKick::default();
        let mut value = 0.0;
        for _ in 0..120 {
            value = kick.step(true, 1.0, &t, 1.0 / 60.0);
        }
        assert!((value - t.sprint_kick_deg).abs() < 0.05);
        // Narrowing back is slower (kick_fall_half_life_s): still half-way-ish after the rise time, gone in 4 s.
        let mut after_rise_time = 0.0;
        for frame in 0..240 {
            value = kick.step(false, 1.0, &t, 1.0 / 60.0);
            if frame == 35 {
                after_rise_time = value;
            }
        }
        assert!(value.abs() < 0.05);
        assert!(after_rise_time > t.sprint_kick_deg * 0.3, "falls slower than it rose: {after_rise_time}");
        kick.step(true, 1.0, &t, 0.5);
        assert_exact_eq!(kick.step(true, 0.0, &t, 0.016), 0.0, "comfort off");
        let mut half = FovKick::default();
        for _ in 0..240 {
            value = half.step(true, 0.5, &t, 1.0 / 60.0);
        }
        assert!((value - t.sprint_kick_deg * 0.5).abs() < 0.05, "scaled");
        assert_exact_eq!(final_fov(60.0, 4.0), 64.0);
        assert_exact_eq!(final_fov(f32::NAN, 0.0), 60.0);
        assert_exact_eq!(final_fov(300.0, 0.0), 170.0);
    }
}
