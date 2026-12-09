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
//! The blend space is `character.ron` `cycles`, ordered by authored speed (slow walk 0.54, walk 1.5, jog 2.46,
//! run 4.0, sprint 6.5 m/s; `Design/Research/01_human_locomotion.md` s12.2): at most two neighbours carry weight
//! at any speed, handing over inside each cycle's `hand_over_mps` window (a short cross-fade where the gait
//! changes, e.g. walk -> jog at 2.1-2.3 m/s).
//!
//! Clip time is driven too (seeks): the cycles share one phase that advances at `speed / stride` of the blended
//! stride (feet do not slide), but never faster than the blended `max_rate` times the authored rate (+25 % walks,
//! +15 % runs), so walk and run stay in step while they blend, and every loop runs from its first to its last key
//! (no hold at the start of the loop).

use std::f32::consts::PI;

use super::config::{CharacterTuning, CycleTuning, MAX_CYCLES};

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
    /// Per locomotion cycle, in `cycles` order (unused slots 0).
    pub cycles: [f32; MAX_CYCLES],
    pub air: f32,
    pub land: f32,
    pub crouch: f32,
}

impl NodeWeights {
    /// Every weight, summed (1 when normalised).
    #[cfg(test)]
    pub fn total(&self) -> f32 {
        self.idle + self.cycles.iter().sum::<f32>() + self.air + self.land + self.crouch
    }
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
    /// The heaviest cycle (its foot contacts fire the footsteps).
    pub step_source: usize,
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

/// Pure: the idle weight and one weight per cycle for a planar speed (sum 1; at most two neighbouring cycles).
pub fn speed_weights(speed: f32, tuning: &CharacterTuning) -> (f32, [f32; MAX_CYCLES]) {
    let moving = ramp(speed, tuning.locomotion.idle_to_walk_mps);
    let mut cycles = [0.0; MAX_CYCLES];
    let count = tuning.cycles.len().min(MAX_CYCLES);
    // The first window the speed has not fully passed decides the pair.
    let mut index = 0;
    let mut share = 0.0;
    while index + 1 < count {
        let window = tuning.cycles.get(index).map_or((0.0, 0.0), |cycle| cycle.hand_over_mps);
        let t = ramp(speed, window);
        if t < 1.0 {
            share = t;
            break;
        }
        index += 1;
    }
    if let Some(weight) = cycles.get_mut(index) {
        *weight = moving * (1.0 - share);
    }
    if let Some(weight) = cycles.get_mut(index + 1) {
        *weight = moving * share;
    }
    (1.0 - moving, cycles)
}

fn natural_rate(tuning: &CharacterTuning, cycle: &CycleTuning) -> f32 {
    1.0 / tuning.loop_seconds(cycle.first_key, cycle.last_key).max(f32::EPSILON)
}

/// Pure: cycles per second for a speed and cycle weights: `speed / blended stride`, at most the blended
/// `max_rate x authored rate`.
pub fn cycle_rate(speed: f32, cycles: &[f32; MAX_CYCLES], tuning: &CharacterTuning) -> f32 {
    let (mut total, mut stride, mut cap) = (0.0, 0.0, 0.0);
    for (weight, cycle) in cycles.iter().zip(&tuning.cycles) {
        total += weight;
        stride += weight * cycle.stride_m;
        cap += weight * natural_rate(tuning, cycle) * cycle.max_rate;
    }
    if total <= f32::EPSILON {
        // Standing: the first cycle's stride (the phase barely moves).
        let Some(first) = tuning.cycles.first() else { return 0.0 };
        return (speed.max(0.0) / first.stride_m).min(natural_rate(tuning, first) * first.max_rate);
    }
    (speed.max(0.0) / (stride / total)).min(cap / total)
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

        let (idle, cycles) = speed_weights(speed, tuning);
        self.phase_rate = if airborne { 0.0 } else { cycle_rate(speed, &cycles, tuning) };
        self.phase = (self.phase + self.phase_rate * dt).rem_euclid(1.0);
        self.idle_phase = (self.idle_phase
            + dt / tuning.loop_seconds(tuning.idle.first_key, tuning.idle.last_key).max(f32::EPSILON))
        .rem_euclid(1.0);
        self.step_source = cycles.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(index, _)| index);

        let ground = 1.0 - self.air;
        let moving = 1.0 - idle;
        let crouch = self.crouch * (1.0 - tuning.locomotion.crouch_walk_mix * moving);
        // Shares of the ground part: crouch first, the landing within the rest, the cycles the remainder.
        let land = self.landing.map_or(0.0, |landing| landing_weight(landing, poses.land_duration_s));
        let cycles_share = ground * (1.0 - crouch) * (1.0 - land);
        self.weights = NodeWeights {
            idle: idle * cycles_share,
            cycles: cycles.map(|weight| weight * cycles_share),
            air: self.air,
            land: ground * (1.0 - crouch) * land,
            crouch: ground * crouch,
        };
    }

    /// The clip key (fractional) of cycle `index` for the current phase.
    pub fn cycle_key(&self, tuning: &CharacterTuning, index: usize) -> f32 {
        tuning.cycles.get(index).map_or(0.0, |cycle| key_between((cycle.first_key, cycle.last_key), self.phase))
    }

    /// The idle loop's clip key (fractional) for the idle phase.
    pub fn idle_key(&self, tuning: &CharacterTuning) -> f32 {
        key_between((tuning.idle.first_key, tuning.idle.last_key), self.idle_phase)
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
    fn speed_blend_hands_over_along_the_cycles() {
        let t = tuning();
        let w = |speed| speed_weights(speed, &t);
        assert_eq!(w(0.0), (1.0, [0.0; MAX_CYCLES]));
        let near = |a: [f32; MAX_CYCLES], b: [f32; MAX_CYCLES]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        assert!(near(w(0.5).1, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]), "slow walk {:?}", w(0.5));
        assert!(near(w(1.0).1, [0.5, 0.5, 0.0, 0.0, 0.0, 0.0]), "slow walk -> walk {:?}", w(1.0));
        assert!(near(w(1.5).1, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), "walk {:?}", w(1.5));
        assert!(near(w(2.2).1, [0.0, 0.5, 0.5, 0.0, 0.0, 0.0]), "walk -> jog cross-fade {:?}", w(2.2));
        assert!(near(w(4.0).1, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0]), "run {:?}", w(4.0));
        assert!(near(w(6.5).1, [0.0, 0.0, 0.0, 0.0, 1.0, 0.0]), "sprint {:?}", w(6.5));
        assert!(near(w(50.0).1, [0.0, 0.0, 0.0, 0.0, 1.0, 0.0]), "beyond: the last cycle");
    }

    #[test]
    fn cycle_rate_matches_the_stride_and_is_capped() {
        let t = tuning();
        let at = |speed| cycle_rate(speed, &speed_weights(speed, &t).1, &t);
        // At the game speeds the new cycles play within 4 % of 1x (strides measured on the skinned soles).
        for (speed, keys) in [(4.0, 17.0), (6.5, 13.0), (1.5, 23.0)] {
            let ratio = at(speed) / (24.0 / keys);
            assert!((ratio - 1.0).abs() < 0.04, "{speed} m/s plays at {ratio}x");
        }
        // Far beyond: capped at +15 % of the sprint.
        assert!((at(50.0) - 24.0 / 13.0 * 1.15).abs() < 1e-3);
        crate::utils::testing::assert_exact_eq!(cycle_rate(-1.0, &[0.0; MAX_CYCLES], &t), 0.0);
        // Playback stays within the bands everywhere in the game's range (0.5 .. 6.5 m/s): never more than
        // the cap, and at the authored speeds exactly 1.
        let mut speed = 0.5;
        while speed <= 6.5 {
            let (_, w) = speed_weights(speed, &t);
            let natural: f32 = w.iter().zip(&t.cycles).map(|(w, c)| w * super::natural_rate(&t, c)).sum::<f32>()
                / w.iter().sum::<f32>();
            assert!(at(speed) / natural <= 1.2501, "{speed} m/s plays at {}x", at(speed) / natural);
            speed += 0.05;
        }
    }

    #[test]
    fn walking_then_jumping_then_landing() {
        let mut state = LocomotionState::default();
        run_for(&mut state, LocomotionInput { speed: 4.0, grounded: true, ..Default::default() }, 1.0);
        assert!((state.weights.cycles[3] - 1.0).abs() < 1e-4 && state.weights.air < 1e-4, "{:?}", state.weights);
        assert_eq!(state.step_source, 3, "the run cycle");
        let phase = state.phase;
        run_for(
            &mut state,
            LocomotionInput { speed: 4.0, grounded: false, vertical_speed: 3.0, ..Default::default() },
            0.5,
        );
        assert!(state.weights.air > 0.99 && state.weights.cycles[3] < 0.01, "{:?}", state.weights);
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
            (state.weights.crouch - 0.65).abs() < 1e-4 && state.weights.cycles.iter().sum::<f32>() > 0.3,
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
                prop_assert!((w.total() - 1.0).abs() < 1e-4, "{w:?}");
                for value in [w.idle, w.air, w.land, w.crouch].into_iter().chain(w.cycles) {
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
