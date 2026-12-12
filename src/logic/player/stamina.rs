//! Stamina (`Design/Research/04_traversal_and_climbing.md` s3.3): one pool per player, drained while climbing,
//! regenerated on walkable ground after a delay. The pure step is exact for any frame length (the delay boundary
//! is split inside a frame), so the pool does not depend on the frame rate. Updated by the climb rule
//! (`climb.rs`), which also reports `StaminaDepleted` / `StaminaRecovered`.

use bevy::prelude::*;

use crate::sdk::physics::StaminaTuning;

/// A player's stamina (inserted by the climb rule, full).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stamina {
    pub value: f32,
    /// Seconds since the last drain (regeneration waits for `regen_delay_s`).
    pub since_drain_s: f32,
    /// Ran out and not yet back to `start_min`.
    pub depleted: bool,
}

impl Stamina {
    /// A full pool.
    pub fn full(tuning: &StaminaTuning) -> Self {
        Self { value: tuning.max, since_drain_s: tuning.regen_delay_s, depleted: false }
    }
}

/// A threshold crossing of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaminaChange {
    Depleted,
    Recovered,
}

/// Pure: one step of `dt` seconds draining `drain_per_s` (0: none); regeneration only `on_ground`, and only for
/// the part of the step after the delay.
pub fn step_stamina(
    stamina: &mut Stamina,
    drain_per_s: f32,
    on_ground: bool,
    dt: f32,
    tuning: &StaminaTuning,
) -> Option<StaminaChange> {
    if !(dt.is_finite() && dt > 0.0) {
        return None;
    }
    if drain_per_s.is_finite() && drain_per_s > 0.0 {
        stamina.value = (stamina.value - drain_per_s * dt).max(0.0);
        stamina.since_drain_s = 0.0;
    } else {
        let before = stamina.since_drain_s;
        stamina.since_drain_s += dt;
        if on_ground {
            let regen_s = (stamina.since_drain_s - before.max(tuning.regen_delay_s)).max(0.0);
            stamina.value += tuning.regen_per_s * regen_s;
        }
    }
    stamina.value = stamina.value.clamp(0.0, tuning.max);
    if !stamina.depleted && stamina.value <= 0.0 {
        stamina.depleted = true;
        Some(StaminaChange::Depleted)
    } else if stamina.depleted && stamina.value >= tuning.start_min {
        stamina.depleted = false;
        Some(StaminaChange::Recovered)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> StaminaTuning {
        StaminaTuning::fallback()
    }

    /// Climb 4 s (moving), hang in the air 1 s, stand 3 s: the same pool at 30, 60, 144 and 240 fps.
    fn run(fps: f32) -> (Stamina, Vec<StaminaChange>) {
        let t = tuning();
        let mut s = Stamina::full(&t);
        let mut changes = Vec::new();
        let dt = 1.0 / fps;
        let mut time = 0.0_f32;
        while time < 8.0 - 1e-4 {
            let (drain, ground) = if time < 4.0 { (t.climb_per_s, false) } else { (0.0, time >= 5.0) };
            changes.extend(step_stamina(&mut s, drain, ground, dt, &t));
            time += dt;
        }
        (s, changes)
    }

    #[test]
    fn drain_delay_and_regen_do_not_depend_on_the_frame_rate() {
        // 100 - 4 x 8 = 68; the delay ends 1.5 s after the climb (t = 5.5, already on the ground from 5.0);
        // 2.5 s of regen x 25 = 62.5 -> full.
        let (reference, _) = run(60.0);
        crate::utils::testing::assert_exact_eq!(reference.value, 100.0);
        for fps in [30.0, 144.0, 240.0] {
            let (s, changes) = run(fps);
            assert!((s.value - reference.value).abs() < 1e-3, "{fps} fps: {s:?}");
            assert!(changes.is_empty(), "{changes:?}");
        }
        // Halfway through the regen: 68 + 25 x (6.5 - 5.5) = 93 at any frame rate.
        let t = tuning();
        for fps in [30.0_f32, 60.0, 144.0] {
            let mut s = Stamina { value: 68.0, since_drain_s: 0.0, depleted: false };
            let n = crate::utils::math::cast::f32_to_u32_saturating((2.5 * fps).round());
            for _ in 0..n {
                step_stamina(&mut s, 0.0, true, 1.0 / fps, &t);
            }
            assert!((s.value - 93.0).abs() < 1e-2, "{fps} fps: {}", s.value);
        }
    }

    #[test]
    fn running_out_and_recovering_are_reported_once() {
        let t = tuning();
        let mut s = Stamina { value: 1.0, since_drain_s: 0.0, depleted: false };
        assert_eq!(step_stamina(&mut s, t.climb_per_s, false, 0.5, &t), Some(StaminaChange::Depleted));
        assert_eq!(step_stamina(&mut s, t.climb_per_s, false, 0.5, &t), None, "never negative, reported once");
        crate::utils::testing::assert_exact_eq!(s.value, 0.0);
        // No regen in the air, and none during the delay.
        assert_eq!(step_stamina(&mut s, 0.0, false, 2.0, &t), None);
        crate::utils::testing::assert_exact_eq!(s.value, 0.0);
        // On the ground: 12.5 -> nothing yet, 25 (>= start_min 20) -> recovered.
        assert_eq!(step_stamina(&mut s, 0.0, true, 0.5, &t), None);
        assert_eq!(step_stamina(&mut s, 0.0, true, 0.5, &t), Some(StaminaChange::Recovered));
        assert_eq!(step_stamina(&mut s, 0.0, true, 0.0, &t), None, "a zero step changes nothing");
    }
}
