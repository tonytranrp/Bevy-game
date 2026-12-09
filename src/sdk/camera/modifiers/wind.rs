//! Wind sway (STUB, Phase 2): a tiny camera sway from `WindState`, times the comfort wind scale (0 with
//! reduce motion or the wind sway setting off). Pure maths, tested.

use bevy::prelude::*;

use crate::sdk::camera::config::WindTuning;

/// Pure: the sway rotation at `time_s` for a wind of `speed_mps`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn wind_sway(time_s: f32, speed_mps: f32, tuning: &WindTuning, scale: f32) -> Quat {
    if !(scale > 0.0 && scale.is_finite() && speed_mps.is_finite() && time_s.is_finite())
        || tuning.full_speed_mps <= 0.0
    {
        return Quat::IDENTITY;
    }
    let strength = (speed_mps / tuning.full_speed_mps).clamp(0.0, 1.0);
    let phase = time_s * tuning.frequency_hz * std::f32::consts::TAU;
    let angle = tuning.max_angle_deg.to_radians() * strength * scale.min(1.0);
    Quat::from_euler(
        EulerRot::YXZ,
        angle * phase.sin(),
        angle * 0.5 * (phase * 0.7).cos(),
        angle * 0.3 * (phase * 1.3).sin(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_off_when_disabled() {
        let t = WindTuning { max_angle_deg: 0.3, frequency_hz: 0.4, full_speed_mps: 15.0 };
        for step in 0..100u8 {
            let q = wind_sway(f32::from(step) * 0.1, 30.0, &t, 1.0);
            assert!(q.angle_between(Quat::IDENTITY) <= 0.3f32.to_radians() * 1.2);
        }
        assert_eq!(wind_sway(1.0, 10.0, &t, 0.0), Quat::IDENTITY);
        assert!(wind_sway(1.0, 0.0, &t, 1.0).angle_between(Quat::IDENTITY) < 1e-6);
        assert_eq!(wind_sway(f32::NAN, 10.0, &t, 1.0), Quat::IDENTITY);
    }
}
