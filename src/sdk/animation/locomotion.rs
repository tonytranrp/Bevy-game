//! The Sentinel's locomotion blend, as pure state + maths (no ECS): from what the body does (planar speed,
//! grounded, vertical speed, crouching, landings) to one weight per animation graph node, the clip times to
//! show, and the root height cancel.
//!
//! Why not `AnimationTransitions`: it cross-fades one main clip at a time, while locomotion needs a 1-D blend
//! space (idle / walk / run weighted by speed, phase-locked) plus layered states (air, landing, crouch).
//! Driving the per-node weights directly with one rule keeps every blend continuous: the inputs are smoothed
//! (air weight half-life, crouch progress rate) or already continuous (the body's speed), and the weights are
//! functions of them.
//!
//! Clip time is driven too (seeks): the cycles share one phase that advances at `speed / stride` (feet do not
//! slide up to `max_playback` times the authored rate), so walk and run stay in step while they blend, and
//! every loop runs from its first to its last key (no hold at the start of the loop).

use std::f32::consts::PI;

use super::config::{CharacterTuning, CycleTuning};

/// The body's state, per frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LocomotionInput {
    /// Planar speed (m/s).
    pub speed: f32,
    pub grounded: bool,
    /// Vertical speed (m/s, + up).
    pub vertical_speed: f32,
    pub crouching: bool,
    /// A landing this frame: its impact speed (m/s).
    pub landed: Option<f32>,
}

/// One weight per graph node.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NodeWeights {
    pub idle: f32,
    pub walk: f32,
    pub run: f32,
    pub air: f32,
    pub land: f32,
    pub crouch: f32,
}

/// Which cycle's foot contacts count (the heavier of walk and run).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepSource {
    #[default]
    Walk,
    Run,
}

/// A landing being shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    pub elapsed_s: f32,
    /// 0..1: how deep (from the impact speed).
    pub intensity: f32,
}

/// The blend state (one per character).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LocomotionState {
    /// Shared walk / run phase, 0..1.
    pub phase: f32,
    /// Cycles per second this frame (0 in the air).
    pub phase_rate: f32,
    pub idle_phase: f32,
    /// Smoothed 0..1.
    pub air: f32,
    /// Smoothed 0..1.
    pub air_tuck: f32,
    /// 0..1, linear at `1 / crouch_time_s`.
    pub crouch: f32,
    pub landing: Option<Landing>,
    pub weights: NodeWeights,
    pub step_source: StepSource,
}

/// Pure: 0 at or below `a`, 1 at or above `b`, linear between.
pub fn ramp(x: f32, (a, b): (f32, f32)) -> f32 {
    if !x.is_finite() || x <= a {
        0.0
    } else if x >= b {
        1.0
    } else {
        (x - a) / (b - a)
    }
}

/// Pure: idle / walk / run weights for a planar speed (sum 1).
pub fn speed_weights(speed: f32, tuning: &CharacterTuning) -> (f32, f32, f32) {
    let moving = ramp(speed, tuning.locomotion.idle_to_walk_mps);
    let running = ramp(speed, tuning.locomotion.walk_to_run_mps);
    (1.0 - moving, moving * (1.0 - running), moving * running)
}

fn natural_rate(tuning: &CharacterTuning, cycle: &CycleTuning) -> f32 {
    1.0 / tuning.loop_seconds(cycle.first_key, cycle.last_key).max(f32::EPSILON)
}

/// Pure: cycles per second for a speed with this run share (0 = walk, 1 = run): `speed / stride`, at most
/// `max_playback` times the blended authored rate.
pub fn cycle_rate(speed: f32, run_share: f32, tuning: &CharacterTuning) -> f32 {
    let share = run_share.clamp(0.0, 1.0);
    let stride = tuning.walk.stride_m + (tuning.run.stride_m - tuning.walk.stride_m) * share;
    let natural = natural_rate(tuning, &tuning.walk)
        + (natural_rate(tuning, &tuning.run) - natural_rate(tuning, &tuning.walk)) * share;
    (speed.max(0.0) / stride).min(natural * tuning.locomotion.max_playback)
}

/// Pure: the landing weight over its duration (0 at both ends, so it never pops) times its intensity.
pub fn landing_weight(landing: Landing, duration_s: f32) -> f32 {
    let u = (landing.elapsed_s / duration_s).clamp(0.0, 1.0);
    (PI * u).sin() * landing.intensity
}

/// Pure: the land clip's key for a landing: down keys over the first half, up keys over the second.
pub fn landing_key(landing: Landing, tuning: &CharacterTuning) -> f32 {
    let p = &tuning.poses;
    let u = (landing.elapsed_s / p.land_duration_s).clamp(0.0, 1.0);
    let lerp_keys = |(a, b): (u32, u32), t: f32| {
        let (a, b) = (crate::utils::math::cast::u32_to_f32(a), crate::utils::math::cast::u32_to_f32(b));
        a + (b - a) * t
    };
    if u < 0.5 { lerp_keys(p.land_down_keys, u * 2.0) } else { lerp_keys(p.land_up_keys, u * 2.0 - 1.0) }
}

/// Pure: a fractional key `t` (0..1) of the way through `keys`.
pub fn key_between((a, b): (u32, u32), t: f32) -> f32 {
    let (a, b) = (crate::utils::math::cast::u32_to_f32(a), crate::utils::math::cast::u32_to_f32(b));
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn approach(current: f32, target: f32, half_life_s: f32, dt: f32) -> f32 {
    if half_life_s <= 0.0 {
        return target;
    }
    target + (current - target) * 0.5_f32.powf(dt / half_life_s)
}

impl LocomotionState {
    /// Advances the blend by `dt` seconds.
    pub fn step(&mut self, input: &LocomotionInput, tuning: &CharacterTuning, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let speed = if input.speed.is_finite() { input.speed.max(0.0) } else { 0.0 };
        let poses = &tuning.poses;

        let airborne = !input.grounded;
        self.air = approach(self.air, if airborne { 1.0 } else { 0.0 }, tuning.blend.air_half_life_s, dt);
        let tuck = if input.vertical_speed > 0.0 { poses.air_tuck_rising } else { poses.air_tuck_falling };
        self.air_tuck = approach(self.air_tuck, tuck, tuning.blend.air_half_life_s, dt);
        let crouch_target = if input.crouching && input.grounded { 1.0 } else { 0.0 };
        let crouch_step = dt / tuning.blend.crouch_time_s;
        self.crouch = if self.crouch < crouch_target {
            (self.crouch + crouch_step).min(crouch_target)
        } else {
            (self.crouch - crouch_step).max(crouch_target)
        };

        let shown = input.landed.filter(|impact| impact.is_finite() && *impact >= poses.land_min_speed_mps);
        if let Some(impact) = shown {
            let intensity =
                ramp(impact, (poses.land_min_speed_mps, poses.land_full_speed_mps)).max(poses.land_min_weight);
            self.landing = Some(Landing { elapsed_s: 0.0, intensity });
        } else if let Some(landing) = self.landing.as_mut() {
            landing.elapsed_s += dt;
            if landing.elapsed_s >= poses.land_duration_s {
                self.landing = None;
            }
        }

        let (idle, walk, run) = speed_weights(speed, tuning);
        let run_share = if walk + run > 0.0 { run / (walk + run) } else { 0.0 };
        self.phase_rate = if airborne { 0.0 } else { cycle_rate(speed, run_share, tuning) };
        self.phase = (self.phase + self.phase_rate * dt).rem_euclid(1.0);
        self.idle_phase = (self.idle_phase
            + dt / tuning.loop_seconds(tuning.idle.first_key, tuning.idle.last_key).max(f32::EPSILON))
        .rem_euclid(1.0);
        self.step_source = if run > walk { StepSource::Run } else { StepSource::Walk };

        let ground = 1.0 - self.air;
        let moving = 1.0 - idle;
        let crouch = self.crouch * (1.0 - tuning.locomotion.crouch_walk_mix * moving);
        // Shares of the ground part: crouch first, the landing within the rest, the cycles the remainder.
        let land = self.landing.map_or(0.0, |landing| landing_weight(landing, poses.land_duration_s));
        let cycles = ground * (1.0 - crouch) * (1.0 - land);
        self.weights = NodeWeights {
            idle: idle * cycles,
            walk: walk * cycles,
            run: run * cycles,
            air: self.air,
            land: ground * (1.0 - crouch) * land,
            crouch: ground * crouch,
        };
    }

    /// The clip key (fractional) of the walk, run and idle loops for the current phases.
    pub fn cycle_keys(&self, tuning: &CharacterTuning) -> (f32, f32, f32) {
        (
            key_between((tuning.walk.first_key, tuning.walk.last_key), self.phase),
            key_between((tuning.run.first_key, tuning.run.last_key), self.phase),
            key_between((tuning.idle.first_key, tuning.idle.last_key), self.idle_phase),
        )
    }

    /// How much of the clips' root height offset to cancel: the air share (in the air the body, not the
    /// feet, carries the character).
    pub fn root_rest_blend(&self) -> f32 {
        self.air
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn tuning() -> CharacterTuning {
        CharacterTuning::fallback()
    }

    fn run_for(state: &mut LocomotionState, input: LocomotionInput, seconds: f32) {
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        while t < seconds {
            state.step(&input, &tuning(), dt);
            t += dt;
        }
    }

    #[test]
    fn speed_blend_hands_over_idle_walk_run() {
        let t = tuning();
        assert_eq!(speed_weights(0.0, &t), (1.0, 0.0, 0.0));
        assert_eq!(speed_weights(1.0, &t), (0.0, 1.0, 0.0));
        assert_eq!(speed_weights(5.0, &t), (0.0, 0.0, 1.0));
        let (i, w, r) = speed_weights(1.7, &t);
        assert!(i.abs() < 1e-6 && (w - 0.5).abs() < 1e-5 && (r - 0.5).abs() < 1e-5);
    }

    #[test]
    fn cycle_rate_matches_the_stride_and_is_capped() {
        let t = tuning();
        // Run at its authored speed: one cycle per 0.8333 s.
        let authored = 2.05 / (20.0 / 24.0);
        assert!((cycle_rate(authored, 1.0, &t) - 1.2).abs() < 1e-4);
        // Sprint 7.5 m/s: 3.66 cycles/s (3.05x), under the 3.2x cap.
        assert!((cycle_rate(7.5, 1.0, &t) - 7.5 / 2.05).abs() < 1e-4);
        // Far beyond: capped at 3.2 x 1.2.
        assert!((cycle_rate(50.0, 1.0, &t) - 3.84).abs() < 1e-4);
        crate::utils::testing::assert_exact_eq!(cycle_rate(-1.0, 0.5, &t), 0.0);
    }

    #[test]
    fn walking_then_jumping_then_landing() {
        let mut state = LocomotionState::default();
        run_for(&mut state, LocomotionInput { speed: 4.0, grounded: true, ..Default::default() }, 1.0);
        assert!((state.weights.run - 1.0).abs() < 1e-4 && state.weights.air < 1e-4, "{:?}", state.weights);
        assert_eq!(state.step_source, StepSource::Run);
        let phase = state.phase;
        run_for(
            &mut state,
            LocomotionInput { speed: 4.0, grounded: false, vertical_speed: 3.0, ..Default::default() },
            0.5,
        );
        assert!(state.weights.air > 0.99 && state.weights.run < 0.01, "{:?}", state.weights);
        crate::utils::testing::assert_exact_eq!(state.phase_rate, 0.0, "the cycle freezes in the air");
        crate::utils::testing::assert_exact_eq!(state.phase, phase);
        assert!((state.air_tuck - tuning().poses.air_tuck_rising).abs() < 1e-3);
        assert!(state.root_rest_blend() > 0.99);
        state.step(
            &LocomotionInput { speed: 0.0, grounded: true, landed: Some(9.0), ..Default::default() },
            &tuning(),
            1.0 / 60.0,
        );
        assert!(state.landing.is_some_and(|l| (l.intensity - 1.0).abs() < 1e-6));
        run_for(&mut state, LocomotionInput { speed: 0.0, grounded: true, ..Default::default() }, 0.25);
        assert!(state.weights.land > 0.9, "mid-landing: {:?}", state.weights);
        run_for(&mut state, LocomotionInput { speed: 0.0, grounded: true, ..Default::default() }, 0.5);
        assert!(state.landing.is_none() && state.weights.idle > 0.99, "{:?}", state.weights);
    }

    #[test]
    fn soft_landings_are_not_shown_and_crouch_ramps() {
        let mut state = LocomotionState::default();
        state.step(&LocomotionInput { grounded: true, landed: Some(1.0), ..Default::default() }, &tuning(), 0.016);
        assert!(state.landing.is_none());
        run_for(&mut state, LocomotionInput { grounded: true, crouching: true, ..Default::default() }, 0.125);
        assert!((state.crouch - 0.5).abs() < 0.07, "half way after half the crouch time: {}", state.crouch);
        run_for(&mut state, LocomotionInput { grounded: true, crouching: true, ..Default::default() }, 0.5);
        assert!((state.weights.crouch - 1.0).abs() < 1e-6);
        run_for(&mut state, LocomotionInput { speed: 1.6, grounded: true, crouching: true, ..Default::default() }, 0.5);
        assert!(
            (state.weights.crouch - 0.65).abs() < 1e-4 && state.weights.walk + state.weights.run > 0.3,
            "crouch walk: {:?}",
            state.weights
        );
    }

    #[test]
    fn landing_keys_go_down_then_up() {
        let t = tuning();
        let at = |elapsed_s| landing_key(Landing { elapsed_s, intensity: 1.0 }, &t);
        crate::utils::testing::assert_exact_eq!(at(0.0), 0.0);
        assert!((at(0.25) - 28.0).abs() < 1e-4, "half way: the up keys start");
        assert!((at(0.125) - 4.0).abs() < 1e-4);
        crate::utils::testing::assert_exact_eq!(at(0.5), 36.0);
        crate::utils::testing::assert_exact_eq!(
            landing_weight(Landing { elapsed_s: 0.0, intensity: 1.0 }, 0.5),
            0.0,
            "no pop at the start"
        );
    }

    proptest! {
        #[test]
        fn weights_stay_normalised_and_continuous(
            steps in proptest::collection::vec((0.0f32..9.0, any::<bool>(), -8.0f32..8.0, any::<bool>(), proptest::option::of(0.0f32..12.0)), 1..120),
        ) {
            let t = tuning();
            let mut state = LocomotionState::default();
            let mut previous = state.weights;
            let mut first = true;
            for (speed, grounded, vertical_speed, crouching, landed) in steps {
                state.step(&LocomotionInput { speed, grounded, vertical_speed, crouching, landed }, &t, 1.0 / 60.0);
                let w = state.weights;
                prop_assert!((w.idle + w.walk + w.run + w.air + w.land + w.crouch - 1.0).abs() < 1e-4, "{w:?}");
                for value in [w.idle, w.walk, w.run, w.air, w.land, w.crouch] {
                    prop_assert!((0.0..=1.0001).contains(&value), "{w:?}");
                }
                prop_assert!((0.0..1.0).contains(&state.phase) && (0.0..1.0).contains(&state.idle_phase));
                if !first {
                    // Air and crouch blend over time: their weights never jump by more than one frame's worth.
                    prop_assert!((w.air - previous.air).abs() <= 0.21, "air {} -> {}", previous.air, w.air);
                }
                previous = w;
                first = false;
            }
        }
    }
}
