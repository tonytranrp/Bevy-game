//! `assets/config/controller.ron`: the character controller's tuning (physics rate, body capsule, walk,
//! jump, crouch, settle hold). Embedded at compile time and validated through the shared embedded-data
//! helper (`sdk::assets::embedded`, contract C4): an invalid file logs every error, inserts
//! `DataError<ControllerTuning>` and the built-in [`ControllerTuning::fallback`] (same values as the file).

use bevy::prelude::*;
use serde::Deserialize;

pub use super::climb_config::{ClimbTuning, SlideTuning, StaminaTuning};

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::WorldDataError;

/// The text compiled into the binary.
pub const CONTROLLER_RON: &str = include_str!("../../../assets/config/controller.ron");

/// Physics stepping.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PhysicsTuning {
    /// Fixed steps per second (Rapier, Tnua and the controller run in `FixedUpdate`).
    pub hz: f32,
    /// Rapier substeps per fixed step.
    pub substeps: u32,
    /// Downward gravity (m/s^2).
    pub gravity_mps2: f32,
    /// Character bodies never fall faster than this (m/s); with continuous collision detection on the body
    /// this keeps long falls from tunnelling through thin ground.
    pub max_fall_speed_mps: f32,
}

/// The body capsule. Feet are at the player's origin.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct BodyTuning {
    pub radius_m: f32,
    /// Top of the capsule above the feet.
    pub height_m: f32,
    /// Gap under the capsule when standing (the spring climbs steps up to this).
    pub step_height_m: f32,
    /// Ground probe disc radius as a fraction of `radius_m`.
    pub sensor_radius_fraction: f32,
    pub mass_kg: f32,
    /// Half-life of the shown feet following the controller's ground distance (s).
    pub feet_follow_half_life_s: f32,
}

impl BodyTuning {
    /// Height of the capsule's centre above the feet when standing = Tnua's float height.
    pub fn float_height_m(&self) -> f32 {
        f32::midpoint(self.height_m, self.step_height_m)
    }

    /// Half the length of the capsule's straight part.
    pub fn half_segment_m(&self) -> f32 {
        ((self.height_m - self.step_height_m) / 2.0 - self.radius_m).max(0.0)
    }
}

/// Ground movement.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WalkTuning {
    /// The true walk (walk toggle, or the stick tilted less than `walk_stick_tilt`).
    pub walk_speed_mps: f32,
    /// The default gait at full stick / any key.
    pub run_speed_mps: f32,
    pub sprint_speed_mps: f32,
    /// Stick tilt (0..1) below which the player walks (speed scales with the tilt up to the walk speed).
    pub walk_stick_tilt: f32,
    pub crouch_speed_mps: f32,
    pub acceleration_mps2: f32,
    pub air_acceleration_mps2: f32,
    pub max_slope_deg: f32,
    pub spring_strength: f32,
    pub spring_dampening: f32,
    pub cling_distance_m: f32,
    pub coyote_time_s: f32,
    /// Coyote time also ends after this much ground covered past the edge: `min(coyote_time_s, this / speed)`
    /// (doc 06 s2.3: 0.12 s at a walk, 0.11 s at 4 m/s, 0.07 s at 6.5 m/s).
    pub coyote_distance_m: f32,
    pub free_fall_extra_gravity_mps2: f32,
}

/// How fast the commanded ground velocity may change (m/s^2): speeding up toward each gait's speed, slowing
/// down from each gait, and turning (the acceleration across the velocity). Applied by the movement rule on
/// top of the controller (whose own `walk.acceleration_mps2` stays high so it tracks the command).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ShapingTuning {
    pub walk_accel_mps2: f32,
    pub run_accel_mps2: f32,
    pub sprint_accel_mps2: f32,
    pub walk_decel_mps2: f32,
    pub run_decel_mps2: f32,
    pub sprint_decel_mps2: f32,
    pub turn_accel_mps2: f32,
    /// Below this speed (m/s) no heading is held: a standing body turns on the spot.
    pub free_heading_mps: f32,
    /// The shaping integrates its own last command (frame-rate independent, the body only moves on fixed steps);
    /// when the body's real velocity is further than this from it (a wall, a landing, a push) it restarts from
    /// the real velocity.
    pub resync_mps: f32,
}

/// Speed on slopes (uphill only): full speed up to `full_deg`, then linear down to `slow_factor` at `slow_deg`,
/// `scramble_factor` up to the controller's `max_slope_deg`; no sprinting uphill above `no_sprint_deg`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SlopeTuning {
    pub full_deg: f32,
    pub slow_deg: f32,
    pub slow_factor: f32,
    pub scramble_factor: f32,
    pub no_sprint_deg: f32,
    /// The ground normal is averaged over 3 x 3 terrain samples this far apart (m): the raw triangle normal
    /// flickers at cell seams (traversal research s3.5).
    pub sample_spacing_m: f32,
}

/// Ledges and mantles (`sdk/physics/traversal.rs`, rules in `logic/player/traversal.rs`; traversal research s3.2,
/// s4.1). Heights are the ledge top above the feet.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct TraversalTuning {
    /// Wall probe: sphere radius, reach beyond the capsule, heights above the feet (lowest first).
    pub probe_radius_m: f32,
    pub reach_m: f32,
    pub probe_heights_m: [f32; 4],
    /// Top probe: sphere radius and how far behind the wall's face it comes down.
    pub top_probe_radius_m: f32,
    pub top_inset_m: f32,
    pub max_top_slope_deg: f32,
    /// Bands: step-up above `step_min_m` (the spring climbs lower), low mantle above `step_up_max_m`, high mantle
    /// above `low_max_m`, nothing above `high_max_m`.
    pub step_min_m: f32,
    pub step_up_max_m: f32,
    pub low_max_m: f32,
    pub high_max_m: f32,
    /// Durations (s) and the share of each spent rising before moving in over the lip.
    pub step_up_s: f32,
    pub low_s: f32,
    pub high_s: f32,
    pub rise_share: f32,
}

/// Jumping.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct JumpTuning {
    pub height_m: f32,
    pub shorten_extra_gravity_mps2: f32,
    pub fall_extra_gravity_mps2: f32,
    /// Extra gravity during take-off (Tnua compensates with a stronger start).
    pub takeoff_extra_gravity_mps2: f32,
    /// Extra gravity near the apex.
    pub peak_prevention_extra_gravity_mps2: f32,
    pub input_buffer_s: f32,
}

/// Crouching.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct CrouchTuning {
    pub sink_m: f32,
}

/// The hold after a spawn or a placement.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SettleTuning {
    pub probe_m: f32,
    pub timeout_s: f32,
}

/// `controller.ron`.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct ControllerTuning {
    pub version: u32,
    pub physics: PhysicsTuning,
    pub body: BodyTuning,
    pub walk: WalkTuning,
    pub shaping: ShapingTuning,
    pub slope: SlopeTuning,
    pub traversal: TraversalTuning,
    pub climb: ClimbTuning,
    pub stamina: StaminaTuning,
    pub slide: SlideTuning,
    pub jump: JumpTuning,
    pub crouch: CrouchTuning,
    pub settle: SettleTuning,
}

impl ControllerTuning {
    /// The built-in values (identical to the shipped file; a test keeps them in sync).
    pub fn fallback() -> Self {
        Self {
            version: 1,
            physics: PhysicsTuning { hz: 60.0, substeps: 1, gravity_mps2: 9.81, max_fall_speed_mps: 25.0 },
            body: BodyTuning {
                radius_m: 0.4,
                height_m: 1.8,
                step_height_m: 0.3,
                sensor_radius_fraction: 0.9,
                mass_kg: 120.0,
                feet_follow_half_life_s: 0.04,
            },
            walk: WalkTuning {
                walk_speed_mps: 1.5,
                run_speed_mps: 4.0,
                sprint_speed_mps: 6.5,
                walk_stick_tilt: 0.5,
                crouch_speed_mps: 1.6,
                acceleration_mps2: 40.0,
                air_acceleration_mps2: 10.0,
                max_slope_deg: 45.0,
                spring_strength: 400.0,
                spring_dampening: 1.2,
                cling_distance_m: 0.4,
                coyote_time_s: 0.12,
                coyote_distance_m: 0.45,
                free_fall_extra_gravity_mps2: 20.0,
            },
            shaping: ShapingTuning {
                walk_accel_mps2: 22.0,
                run_accel_mps2: 22.0,
                sprint_accel_mps2: 9.0,
                walk_decel_mps2: 26.0,
                run_decel_mps2: 26.0,
                sprint_decel_mps2: 26.0,
                turn_accel_mps2: 20.0,
                free_heading_mps: 0.3,
                resync_mps: 1.0,
            },
            slope: SlopeTuning {
                full_deg: 25.0,
                slow_deg: 38.0,
                slow_factor: 0.6,
                scramble_factor: 0.4,
                no_sprint_deg: 30.0,
                sample_spacing_m: 1.0,
            },
            traversal: TraversalTuning {
                probe_radius_m: 0.2,
                reach_m: 0.6,
                probe_heights_m: [0.4, 0.9, 1.4, 1.9],
                top_probe_radius_m: 0.15,
                top_inset_m: 0.3,
                max_top_slope_deg: 35.0,
                step_min_m: 0.3,
                step_up_max_m: 0.6,
                low_max_m: 1.2,
                high_max_m: 2.2,
                step_up_s: 0.25,
                low_s: 0.55,
                high_s: 1.1,
                rise_share: 0.55,
            },
            climb: ClimbTuning::fallback(),
            stamina: StaminaTuning::fallback(),
            slide: SlideTuning::fallback(),
            jump: JumpTuning {
                height_m: 1.1,
                shorten_extra_gravity_mps2: 40.0,
                fall_extra_gravity_mps2: 15.0,
                takeoff_extra_gravity_mps2: 0.0,
                peak_prevention_extra_gravity_mps2: 0.0,
                input_buffer_s: 0.12,
            },
            crouch: CrouchTuning { sink_m: 0.2 },
            settle: SettleTuning { probe_m: 60.0, timeout_s: 25.0 },
        }
    }

    /// One fixed step (s).
    pub fn fixed_dt(&self) -> f32 {
        1.0 / self.physics.hz
    }
}

/// The ledge bands and probe sizes of [`TraversalTuning`].
fn validate_traversal(tr: &TraversalTuning, errors: &mut Vec<WorldDataError>) {
    if !(0.0 < tr.step_min_m
        && tr.step_min_m < tr.step_up_max_m
        && tr.step_up_max_m < tr.low_max_m
        && tr.low_max_m < tr.high_max_m)
    {
        bad(errors, "traversal: 0 < step_min_m < step_up_max_m < low_max_m < high_max_m");
    }
    if ![tr.probe_radius_m, tr.reach_m, tr.top_probe_radius_m, tr.top_inset_m, tr.step_up_s, tr.low_s, tr.high_s]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
        || !(0.05..=0.95).contains(&tr.rise_share)
        || !tr.probe_heights_m.windows(2).all(|w| matches!(w, [a, b] if a < b))
    {
        bad(errors, "traversal: radii, reach, inset and durations > 0, rise_share 0.05..=0.95, heights rising");
    }
}

fn bad(errors: &mut Vec<WorldDataError>, what: &str) {
    errors.push(WorldDataError::BadNumber { what: what.to_owned() });
}

fn positive(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(value.is_finite() && value > 0.0) {
        bad(errors, what);
    }
}

fn non_negative(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(value.is_finite() && value >= 0.0) {
        bad(errors, what);
    }
}

impl EmbeddedData for ControllerTuning {
    const NAME: &'static str = "controller tuning";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        CONTROLLER_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        let (phys, body, walk, jump) = (&self.physics, &self.body, &self.walk, &self.jump);
        positive(&mut errors, "physics.hz", phys.hz);
        if !(1..=16).contains(&phys.substeps) {
            bad(&mut errors, "physics.substeps: 1..=16");
        }
        positive(&mut errors, "physics.gravity_mps2", phys.gravity_mps2);
        positive(&mut errors, "physics.max_fall_speed_mps", phys.max_fall_speed_mps);
        for (what, value) in [
            ("body.radius_m", body.radius_m),
            ("body.height_m", body.height_m),
            ("body.step_height_m", body.step_height_m),
            ("body.mass_kg", body.mass_kg),
        ] {
            positive(&mut errors, what, value);
        }
        if body.height_m - body.step_height_m < 2.0 * body.radius_m {
            bad(&mut errors, "body: height_m - step_height_m must be at least twice radius_m");
        }
        if !(body.sensor_radius_fraction > 0.0 && body.sensor_radius_fraction <= 1.0) {
            bad(&mut errors, "body.sensor_radius_fraction: in (0, 1]");
        }
        for (what, value) in [
            ("walk.walk_speed_mps", walk.walk_speed_mps),
            ("walk.run_speed_mps", walk.run_speed_mps),
            ("walk.sprint_speed_mps", walk.sprint_speed_mps),
            ("shaping.walk_accel_mps2", self.shaping.walk_accel_mps2),
            ("shaping.run_accel_mps2", self.shaping.run_accel_mps2),
            ("shaping.sprint_accel_mps2", self.shaping.sprint_accel_mps2),
            ("shaping.walk_decel_mps2", self.shaping.walk_decel_mps2),
            ("shaping.run_decel_mps2", self.shaping.run_decel_mps2),
            ("shaping.sprint_decel_mps2", self.shaping.sprint_decel_mps2),
            ("shaping.turn_accel_mps2", self.shaping.turn_accel_mps2),
            ("shaping.free_heading_mps", self.shaping.free_heading_mps),
            ("shaping.resync_mps", self.shaping.resync_mps),
            ("slope.sample_spacing_m", self.slope.sample_spacing_m),
            ("walk.crouch_speed_mps", walk.crouch_speed_mps),
            ("walk.acceleration_mps2", walk.acceleration_mps2),
            ("walk.spring_strength", walk.spring_strength),
            ("walk.cling_distance_m", walk.cling_distance_m),
        ] {
            positive(&mut errors, what, value);
        }
        for (what, value) in [
            ("walk.air_acceleration_mps2", walk.air_acceleration_mps2),
            ("walk.coyote_time_s", walk.coyote_time_s),
            ("walk.coyote_distance_m", walk.coyote_distance_m),
            ("walk.free_fall_extra_gravity_mps2", walk.free_fall_extra_gravity_mps2),
            ("jump.shorten_extra_gravity_mps2", jump.shorten_extra_gravity_mps2),
            ("jump.fall_extra_gravity_mps2", jump.fall_extra_gravity_mps2),
            ("jump.input_buffer_s", jump.input_buffer_s),
            ("jump.takeoff_extra_gravity_mps2", jump.takeoff_extra_gravity_mps2),
            ("jump.peak_prevention_extra_gravity_mps2", jump.peak_prevention_extra_gravity_mps2),
            ("crouch.sink_m", self.crouch.sink_m),
            ("body.feet_follow_half_life_s", body.feet_follow_half_life_s),
        ] {
            non_negative(&mut errors, what, value);
        }
        if !(walk.walk_speed_mps <= walk.run_speed_mps && walk.run_speed_mps <= walk.sprint_speed_mps) {
            bad(&mut errors, "walk: walk_speed_mps <= run_speed_mps <= sprint_speed_mps");
        }
        validate_traversal(&self.traversal, &mut errors);
        super::climb_config::validate(&self.climb, &self.stamina, &self.slide, walk.max_slope_deg, &mut errors);
        let slope = &self.slope;
        if !(0.0 <= slope.full_deg && slope.full_deg < slope.slow_deg && slope.slow_deg <= walk.max_slope_deg) {
            bad(&mut errors, "slope: 0 <= full_deg < slow_deg <= walk.max_slope_deg");
        }
        if !((0.0..=1.0).contains(&slope.slow_factor) && (0.0..=1.0).contains(&slope.scramble_factor)) {
            bad(&mut errors, "slope: factors in 0..=1");
        }
        if !(walk.walk_stick_tilt > 0.0 && walk.walk_stick_tilt < 1.0) {
            bad(&mut errors, "walk.walk_stick_tilt: in (0, 1)");
        }
        if !(walk.max_slope_deg > 0.0 && walk.max_slope_deg < 90.0) {
            bad(&mut errors, "walk.max_slope_deg: in (0, 90)");
        }
        if !(walk.spring_dampening > 0.0 && walk.spring_dampening < 2.0) {
            bad(&mut errors, "walk.spring_dampening: in (0, 2) (2 and above launches the body)");
        }
        positive(&mut errors, "jump.height_m", jump.height_m);
        if self.crouch.sink_m >= body.step_height_m {
            bad(&mut errors, "crouch.sink_m: below body.step_height_m (the capsule would touch the ground)");
        }
        positive(&mut errors, "settle.probe_m", self.settle.probe_m);
        non_negative(&mut errors, "settle.timeout_s", self.settle.timeout_s);
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self::fallback())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_is_valid_and_matches_the_fallback() {
        let tuning = ControllerTuning::embedded().unwrap_or_else(|errors| panic!("{errors}"));
        assert_eq!(tuning, ControllerTuning::fallback(), "keep fallback() in sync with controller.ron");
        assert!(ControllerTuning::fallback().validate().is_empty());
        // Derived geometry: centre 1.05 m up, capsule 0.3..1.8 m.
        assert!((tuning.body.float_height_m() - 1.05).abs() < 1e-6);
        assert!((tuning.body.half_segment_m() - 0.35).abs() < 1e-6);
        assert!((tuning.fixed_dt() - 1.0 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn bad_values_are_reported() {
        let mut t = ControllerTuning::fallback();
        t.physics.hz = 0.0;
        t.body.step_height_m = 1.2;
        t.walk.max_slope_deg = 95.0;
        t.walk.spring_dampening = 2.0;
        t.walk.sprint_speed_mps = 1.0;
        t.crouch.sink_m = 1.5;
        t.physics.substeps = 0;
        let errors: Vec<String> = t.validate().iter().map(ToString::to_string).collect();
        for expected in [
            "physics.hz",
            "physics.substeps",
            "height_m - step_height_m",
            "max_slope_deg",
            "spring_dampening",
            "walk_speed_mps <= run_speed_mps",
            "crouch.sink_m",
        ] {
            assert!(errors.iter().any(|e| e.contains(expected)), "{expected} not in {errors:?}");
        }
        assert!(ControllerTuning::parse("(version: 2)").is_err());
    }
}
