//! Look-ahead (STUB, Phase 2): the pivot leads slightly in the movement direction at speed. Pure maths,
//! tested; not wired into the live pipeline yet.

use bevy::prelude::*;

use crate::sdk::camera::config::LookAheadTuning;

/// Pure: the pivot offset for a target moving at `velocity` (flat lead, `lead_s` x speed, capped at
/// `max_m`, nothing below `min_speed_mps`).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Phase 2/3 camera stub (Design/GAME-Camera.md): pure maths unit-tested now, wired when its feature lands"
    )
)]
pub fn look_ahead_offset(velocity: Vec3, tuning: &LookAheadTuning) -> Vec3 {
    let flat = velocity.with_y(0.0);
    let speed = flat.length();
    if !speed.is_finite() || speed < tuning.min_speed_mps {
        return Vec3::ZERO;
    }
    (flat * tuning.lead_s.max(0.0)).clamp_length_max(tuning.max_m.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leads_with_speed_and_caps() {
        let t = LookAheadTuning { lead_s: 0.25, max_m: 0.6, min_speed_mps: 1.0 };
        assert_eq!(look_ahead_offset(Vec3::new(0.5, 0.0, 0.0), &t), Vec3::ZERO, "too slow");
        assert!((look_ahead_offset(Vec3::new(2.0, 5.0, 0.0), &t) - Vec3::new(0.5, 0.0, 0.0)).length() < 1e-6, "flat");
        assert!((look_ahead_offset(Vec3::new(0.0, 0.0, -10.0), &t).length() - 0.6).abs() < 1e-6, "capped");
        assert_eq!(look_ahead_offset(Vec3::splat(f32::NAN), &t), Vec3::ZERO);
    }
}
