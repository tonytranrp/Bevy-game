//! Pure validation of [`CameraTuning`]: every rule violation as a typed `WorldDataError` naming the
//! field (empty = valid). Nothing here panics or touches the ECS.

use crate::sdk::camera::config::{CameraTuning, InteractionShot, MinMax, RangeDefault};
use crate::sdk::world::validate::{WorldDataError, check_ascii, check_non_negative, check_positive};

/// Largest vertical FOV a lens may ask for (degrees).
const MAX_FOV_DEG: f32 = 170.0;
/// Pitch limits must stay short of straight up/down (degrees).
const MAX_PITCH_DEG: f32 = 89.0;
/// The far plane must reach past the largest region (m).
const MIN_FAR_M: f32 = 2500.0;
/// Contact shadow ray-march steps (cost grows linearly).
const MAX_CONTACT_SHADOW_STEPS: u32 = 64;

fn bad(errors: &mut Vec<WorldDataError>, what: impl Into<String>) {
    errors.push(WorldDataError::BadNumber { what: what.into() });
}

fn check_range_default(errors: &mut Vec<WorldDataError>, what: &str, range: RangeDefault) {
    let RangeDefault { min, default, max } = range;
    if !([min, default, max].iter().all(|v| v.is_finite()) && min > 0.0 && min <= default && default <= max) {
        bad(errors, format!("{what}: need 0 < min <= default <= max"));
    }
}

fn check_fov(errors: &mut Vec<WorldDataError>, what: &str, value: f32) {
    if !(value.is_finite() && (1.0..=MAX_FOV_DEG).contains(&value)) {
        bad(errors, format!("{what}: FOV must be 1..={MAX_FOV_DEG} degrees"));
    }
}

fn check_min_max_fov(errors: &mut Vec<WorldDataError>, what: &str, range: MinMax) {
    check_fov(errors, &format!("{what}.min"), range.min);
    check_fov(errors, &format!("{what}.max"), range.max);
    if range.min >= range.max {
        bad(errors, format!("{what}: min must be below max"));
    }
}

/// Every rule of the camera tuning.
pub fn validate(t: &CameraTuning) -> Vec<WorldDataError> {
    let mut found = Vec::new();
    validate_view(t, &mut found);
    validate_physics_and_effects(t, &mut found);
    validate_data(t, &mut found);
    found
}

/// Look, orbit, aim, FOV.
fn validate_view(t: &CameraTuning, errors: &mut Vec<WorldDataError>) {
    check_positive(errors, "look.sensitivity_x", t.look.sensitivity_x);
    check_positive(errors, "look.sensitivity_y", t.look.sensitivity_y);

    let orbit = &t.orbit;
    check_non_negative(errors, "orbit.pivot_height_m", orbit.pivot_height_m);
    check_non_negative(errors, "orbit.shoulder_offset_m", orbit.shoulder_offset_m);
    check_range_default(errors, "orbit.distance_m", orbit.distance_m);
    let pitch = orbit.pitch_deg;
    if !(pitch.min.is_finite()
        && pitch.max.is_finite()
        && pitch.min < pitch.max
        && pitch.min >= -MAX_PITCH_DEG
        && pitch.max <= MAX_PITCH_DEG)
    {
        bad(errors, format!("orbit.pitch_deg: need -{MAX_PITCH_DEG} <= min < max <= {MAX_PITCH_DEG}"));
    }
    check_positive(errors, "orbit.zoom_step_m", orbit.zoom_step_m);
    check_non_negative(errors, "orbit.recenter_after_s", orbit.recenter_after_s);
    check_non_negative(errors, "orbit.recenter_half_life_s", orbit.recenter_half_life_s);
    if !(orbit.start_pitch_deg.is_finite() && orbit.start_pitch_deg >= pitch.min && orbit.start_pitch_deg <= pitch.max)
    {
        bad(errors, "orbit.start_pitch_deg: must be within pitch_deg");
    }
    check_positive(errors, "orbit.recenter_max_rate_deg_s", orbit.recenter_max_rate_deg_s);
    check_positive(errors, "orbit.recenter_max_accel_deg_s2", orbit.recenter_max_accel_deg_s2);
    if !(orbit.recenter_max_input_deg.is_finite() && (0.0..=90.0).contains(&orbit.recenter_max_input_deg)) {
        bad(errors, "orbit.recenter_max_input_deg: must be 0..=90");
    }
    check_positive(errors, "orbit.recenter_done_deg", orbit.recenter_done_deg);
    let smooth = &orbit.smoothing;
    check_non_negative(errors, "orbit.smoothing.position_half_life_s", smooth.position_half_life_s);
    check_non_negative(errors, "orbit.smoothing.rotation_half_life_s", smooth.rotation_half_life_s);
    check_non_negative(errors, "orbit.smoothing.vertical_half_life_s", smooth.vertical_half_life_s);
    check_non_negative(errors, "orbit.smoothing.distance_half_life_s", smooth.distance_half_life_s);
    check_non_negative(errors, "orbit.smoothing.dead_zone_m", smooth.dead_zone_m);

    let aim = &t.aim;
    check_positive(errors, "aim.distance_m", aim.distance_m);
    if !(aim.fov_scale.is_finite() && aim.fov_scale > 0.1 && aim.fov_scale <= 1.0) {
        bad(errors, "aim.fov_scale: in (0.1, 1]");
    }
    check_non_negative(errors, "aim.shoulder_offset_m", aim.shoulder_offset_m);
    check_non_negative(errors, "aim.pivot_height_m", aim.pivot_height_m);
    check_non_negative(errors, "aim.blend_s", aim.blend_s);
    check_positive(errors, "aim.max_range_m", aim.max_range_m);

    let fov = &t.fov;
    check_fov(errors, "fov.min_deg", fov.min_deg);
    check_fov(errors, "fov.max_deg", fov.max_deg);
    if !(fov.min_deg <= fov.default_deg && fov.default_deg <= fov.max_deg) {
        bad(errors, "fov.default_deg: need min_deg <= default_deg <= max_deg");
    }
    check_non_negative(errors, "fov.sprint_kick_deg", fov.sprint_kick_deg);
    check_non_negative(errors, "fov.kick_half_life_s", fov.kick_half_life_s);
    check_non_negative(errors, "fov.kick_fall_half_life_s", fov.kick_fall_half_life_s);
}

/// Collision, fades, shake, the Phase 2 modes' numbers, lens, blends.
fn validate_physics_and_effects(t: &CameraTuning, errors: &mut Vec<WorldDataError>) {
    let orbit = &t.orbit;
    let col = &t.collision;
    check_positive(errors, "collision.radius_m", col.radius_m);
    check_non_negative(errors, "collision.pull_in_half_life_s", col.pull_in_half_life_s);
    check_non_negative(errors, "collision.ease_out_half_life_s", col.ease_out_half_life_s);
    check_non_negative(errors, "collision.near_limit_m", col.near_limit_m);
    if col.near_limit_m >= orbit.distance_m.min {
        bad(errors, "collision.near_limit_m: must be below orbit.distance_m.min");
    }
    check_non_negative(errors, "collision.hysteresis_m", col.hysteresis_m);
    check_non_negative(errors, "collision.obstructed_report_m", col.obstructed_report_m);
    check_positive(errors, "collision.target_radius_m", col.target_radius_m);
    if !(col.target_height_m.is_finite() && col.target_height_m >= 2.0 * col.target_radius_m) {
        bad(errors, "collision.target_height_m: must be at least twice target_radius_m");
    }
    check_non_negative(errors, "collision.terrain_margin_m", col.terrain_margin_m);

    check_non_negative(errors, "self_fade.end_m", t.self_fade.end_m);
    if !(t.self_fade.start_m.is_finite() && t.self_fade.start_m > t.self_fade.end_m) {
        bad(errors, "self_fade.start_m: must be above end_m");
    }

    let shake = &t.shake;
    check_non_negative(errors, "shake.max_angle_deg", shake.max_angle_deg);
    check_non_negative(errors, "shake.max_offset_m", shake.max_offset_m);
    check_positive(errors, "shake.decay_per_s", shake.decay_per_s);
    check_positive(errors, "shake.frequency_hz", shake.frequency_hz);
    check_non_negative(errors, "shake.impulse_half_life_s", shake.impulse_half_life_s);

    check_non_negative(errors, "traversal.distance_add_m", t.traversal.distance_add_m);
    if !(t.traversal.swing_deg.is_finite() && (0.0..=180.0).contains(&t.traversal.swing_deg)) {
        bad(errors, "traversal.swing_deg: must be 0..=180");
    }
    check_non_negative(errors, "traversal.override_hold_s", t.traversal.override_hold_s);

    check_positive(errors, "framing.radius_m", t.framing.radius_m);
    check_non_negative(errors, "framing.max_pivot_shift_m", t.framing.max_pivot_shift_m);
    check_non_negative(errors, "framing.max_distance_add_m", t.framing.max_distance_add_m);

    check_non_negative(errors, "look_ahead.lead_s", t.look_ahead.lead_s);
    check_non_negative(errors, "look_ahead.max_m", t.look_ahead.max_m);
    check_non_negative(errors, "look_ahead.min_speed_mps", t.look_ahead.min_speed_mps);

    check_non_negative(errors, "wind.max_angle_deg", t.wind.max_angle_deg);
    check_non_negative(errors, "wind.frequency_hz", t.wind.frequency_hz);
    check_positive(errors, "wind.full_speed_mps", t.wind.full_speed_mps);

    check_non_negative(errors, "interior.blend_s", t.interior.blend_s);
    check_positive(errors, "facing.turn_rate_deg_s", t.facing.turn_rate_deg_s);
    check_positive(errors, "dev_free.speed_mps", t.dev_free.speed_mps);
    if !(t.dev_free.sprint_multiplier.is_finite() && t.dev_free.sprint_multiplier >= 1.0) {
        bad(errors, "dev_free.sprint_multiplier: must be >= 1");
    }

    check_non_negative(errors, "blends.default_s", t.blends.default_s);
    check_non_negative(errors, "blends.cut_settle_s", t.blends.cut_settle_s);

    check_positive(errors, "lens.near_m", t.lens.near_m);
    if !(t.lens.far_m.is_finite() && t.lens.far_m >= MIN_FAR_M && t.lens.far_m > t.lens.near_m) {
        bad(errors, format!("lens.far_m: must be at least {MIN_FAR_M} m and beyond near_m"));
    }
}

/// Profiles, interactions, presets, photo, spots, dev.
fn validate_data(t: &CameraTuning, errors: &mut Vec<WorldDataError>) {
    for (name, profile) in [
        ("low", &t.profiles.low),
        ("medium", &t.profiles.medium),
        ("high", &t.profiles.high),
        ("ultra", &t.profiles.ultra),
    ] {
        if profile.contact_shadow_steps > MAX_CONTACT_SHADOW_STEPS {
            bad(errors, format!("profiles.{name}.contact_shadow_steps: at most {MAX_CONTACT_SHADOW_STEPS}"));
        }
        if !(profile.shadow_map_size.is_power_of_two() && (256..=8192).contains(&profile.shadow_map_size)) {
            bad(errors, format!("profiles.{name}.shadow_map_size: a power of two in 256..=8192"));
        }
    }
    if t.interactions.is_empty() {
        errors.push(WorldDataError::Empty { what: "interactions" });
    }
    for (name, shot) in &t.interactions {
        check_ascii(errors, name, false);
        match *shot {
            InteractionShot::PushIn { distance_m, fov_deg, duration_s } => {
                check_positive(errors, &format!("interactions.{name}.distance_m"), distance_m);
                check_fov(errors, &format!("interactions.{name}.fov_deg"), fov_deg);
                check_non_negative(errors, &format!("interactions.{name}.duration_s"), duration_s);
            }
            InteractionShot::Inspect { distance_m } => {
                check_positive(errors, &format!("interactions.{name}.distance_m"), distance_m);
            }
        }
    }
    for (name, preset) in &t.presets {
        check_ascii(errors, name, false);
        check_positive(errors, &format!("presets.{name}.distance_m"), preset.distance_m);
        check_non_negative(errors, &format!("presets.{name}.pivot_height_m"), preset.pivot_height_m);
    }

    check_positive(errors, "photo.max_distance_m", t.photo.max_distance_m);
    check_min_max_fov(errors, "photo.fov_deg", t.photo.fov_deg);

    for (index, spot) in t.spots.iter().enumerate() {
        check_ascii(errors, &spot.name, false);
        if !(spot.position.iter().all(|v| v.is_finite())
            && spot.yaw_deg.is_finite()
            && spot.pitch_deg.is_finite()
            && spot.pitch_deg.abs() <= MAX_PITCH_DEG)
        {
            bad(errors, format!("spots[{index}]: finite position and yaw, pitch within +-{MAX_PITCH_DEG}"));
        }
    }

    check_positive(errors, "dev.reload_poll_s", t.dev.reload_poll_s);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::camera::config::{CAMERA_RON, CameraPreset};

    fn valid() -> CameraTuning {
        CameraTuning::from_ron(CAMERA_RON).expect("embedded camera.ron is valid")
    }

    /// One broken field per case, with the field name the error must start with.
    #[expect(clippy::too_many_lines, reason = "one table row per invalid field; splitting it would scatter the table")]
    fn bad_field_cases() -> Vec<(&'static str, fn(&mut CameraTuning))> {
        vec![
            ("look.sensitivity_x", |t| t.look.sensitivity_x = 0.0),
            ("look.sensitivity_y", |t| t.look.sensitivity_y = f32::NAN),
            ("orbit.pivot_height_m", |t| t.orbit.pivot_height_m = -1.0),
            ("orbit.shoulder_offset_m", |t| t.orbit.shoulder_offset_m = -0.1),
            ("orbit.distance_m", |t| t.orbit.distance_m.default = 9.0),
            ("orbit.distance_m", |t| t.orbit.distance_m.min = 0.0),
            ("orbit.pitch_deg", |t| t.orbit.pitch_deg.min = 80.0),
            ("orbit.pitch_deg", |t| t.orbit.pitch_deg.max = 90.0),
            ("orbit.zoom_step_m", |t| t.orbit.zoom_step_m = 0.0),
            ("orbit.recenter_after_s", |t| t.orbit.recenter_after_s = -1.0),
            ("orbit.recenter_half_life_s", |t| t.orbit.recenter_half_life_s = f32::INFINITY),
            ("orbit.start_pitch_deg", |t| t.orbit.start_pitch_deg = -85.0),
            ("orbit.recenter_max_rate_deg_s", |t| t.orbit.recenter_max_rate_deg_s = 0.0),
            ("orbit.recenter_max_input_deg", |t| t.orbit.recenter_max_input_deg = 120.0),
            ("orbit.recenter_done_deg", |t| t.orbit.recenter_done_deg = 0.0),
            ("orbit.smoothing.position_half_life_s", |t| t.orbit.smoothing.position_half_life_s = -0.1),
            ("orbit.smoothing.rotation_half_life_s", |t| t.orbit.smoothing.rotation_half_life_s = f32::NAN),
            ("orbit.smoothing.distance_half_life_s", |t| t.orbit.smoothing.distance_half_life_s = -1.0),
            ("orbit.smoothing.dead_zone_m", |t| t.orbit.smoothing.dead_zone_m = -1.0),
            ("aim.distance_m", |t| t.aim.distance_m = 0.0),
            ("aim.fov_scale", |t| t.aim.fov_scale = 2.0),
            ("aim.shoulder_offset_m", |t| t.aim.shoulder_offset_m = -1.0),
            ("aim.pivot_height_m", |t| t.aim.pivot_height_m = -1.0),
            ("aim.blend_s", |t| t.aim.blend_s = -1.0),
            ("aim.max_range_m", |t| t.aim.max_range_m = 0.0),
            ("fov.min_deg", |t| t.fov.min_deg = 0.0),
            ("fov.max_deg", |t| t.fov.max_deg = 400.0),
            ("fov.default_deg", |t| t.fov.default_deg = 85.0),
            ("fov.sprint_kick_deg", |t| t.fov.sprint_kick_deg = -2.0),
            ("fov.kick_half_life_s", |t| t.fov.kick_half_life_s = -2.0),
            ("collision.radius_m", |t| t.collision.radius_m = 0.0),
            ("collision.pull_in_half_life_s", |t| t.collision.pull_in_half_life_s = -1.0),
            ("collision.ease_out_half_life_s", |t| t.collision.ease_out_half_life_s = f32::NAN),
            ("collision.near_limit_m", |t| t.collision.near_limit_m = 5.0),
            ("collision.hysteresis_m", |t| t.collision.hysteresis_m = -1.0),
            ("collision.obstructed_report_m", |t| t.collision.obstructed_report_m = -1.0),
            ("collision.target_radius_m", |t| t.collision.target_radius_m = 0.0),
            ("collision.target_height_m", |t| t.collision.target_height_m = 0.5),
            ("collision.terrain_margin_m", |t| t.collision.terrain_margin_m = -0.1),
            ("self_fade.end_m", |t| t.self_fade.end_m = -0.1),
            ("self_fade.start_m", |t| t.self_fade.start_m = 0.1),
            ("shake.max_angle_deg", |t| t.shake.max_angle_deg = -1.0),
            ("shake.max_offset_m", |t| t.shake.max_offset_m = -1.0),
            ("shake.decay_per_s", |t| t.shake.decay_per_s = 0.0),
            ("shake.frequency_hz", |t| t.shake.frequency_hz = 0.0),
            ("shake.impulse_half_life_s", |t| t.shake.impulse_half_life_s = -1.0),
            ("traversal.distance_add_m", |t| t.traversal.distance_add_m = -1.0),
            ("traversal.swing_deg", |t| t.traversal.swing_deg = 270.0),
            ("traversal.override_hold_s", |t| t.traversal.override_hold_s = -1.0),
            ("framing.radius_m", |t| t.framing.radius_m = 0.0),
            ("framing.max_pivot_shift_m", |t| t.framing.max_pivot_shift_m = -1.0),
            ("framing.max_distance_add_m", |t| t.framing.max_distance_add_m = -1.0),
            ("look_ahead.lead_s", |t| t.look_ahead.lead_s = -1.0),
            ("look_ahead.max_m", |t| t.look_ahead.max_m = -1.0),
            ("look_ahead.min_speed_mps", |t| t.look_ahead.min_speed_mps = -1.0),
            ("wind.max_angle_deg", |t| t.wind.max_angle_deg = -1.0),
            ("wind.frequency_hz", |t| t.wind.frequency_hz = -1.0),
            ("wind.full_speed_mps", |t| t.wind.full_speed_mps = 0.0),
            ("interior.blend_s", |t| t.interior.blend_s = -1.0),
            ("facing.turn_rate_deg_s", |t| t.facing.turn_rate_deg_s = 0.0),
            ("dev_free.speed_mps", |t| t.dev_free.speed_mps = 0.0),
            ("dev_free.sprint_multiplier", |t| t.dev_free.sprint_multiplier = 0.5),
            ("blends.default_s", |t| t.blends.default_s = -1.0),
            ("blends.cut_settle_s", |t| t.blends.cut_settle_s = -1.0),
            ("lens.near_m", |t| t.lens.near_m = 0.0),
            ("lens.far_m", |t| t.lens.far_m = 500.0),
            ("interactions.pick_up.distance_m", |t| {
                t.interactions.insert(
                    "pick_up".to_owned(),
                    InteractionShot::PushIn { distance_m: 0.0, fov_deg: 50.0, duration_s: 0.4 },
                );
            }),
            ("interactions.pick_up.fov_deg", |t| {
                t.interactions.insert(
                    "pick_up".to_owned(),
                    InteractionShot::PushIn { distance_m: 1.0, fov_deg: 0.0, duration_s: 0.4 },
                );
            }),
            ("interactions.pick_up.duration_s", |t| {
                t.interactions.insert(
                    "pick_up".to_owned(),
                    InteractionShot::PushIn { distance_m: 1.0, fov_deg: 50.0, duration_s: -1.0 },
                );
            }),
            ("interactions.inspect.distance_m", |t| {
                t.interactions.insert("inspect".to_owned(), InteractionShot::Inspect { distance_m: -1.0 });
            }),
            ("presets.lab_interior.distance_m", |t| {
                t.presets.insert("lab_interior".to_owned(), CameraPreset { distance_m: 0.0, pivot_height_m: 1.0 });
            }),
            ("presets.lab_interior.pivot_height_m", |t| {
                t.presets.insert("lab_interior".to_owned(), CameraPreset { distance_m: 2.0, pivot_height_m: -1.0 });
            }),
            ("photo.max_distance_m", |t| t.photo.max_distance_m = 0.0),
            ("photo.fov_deg", |t| t.photo.fov_deg.min = 95.0),
            ("spots[0]", |t| {
                if let Some(spot) = t.spots.first_mut() {
                    spot.pitch_deg = 95.0;
                }
            }),
            ("dev.reload_poll_s", |t| t.dev.reload_poll_s = 0.0),
            ("profiles.ultra.contact_shadow_steps", |t| t.profiles.ultra.contact_shadow_steps = 500),
            ("profiles.low.shadow_map_size", |t| t.profiles.low.shadow_map_size = 1000),
        ]
    }

    #[test]
    fn rejects_each_bad_field_with_a_reason() {
        for (field, case) in bad_field_cases() {
            let mut tuning = valid();
            case(&mut tuning);
            let errors = validate(&tuning);
            assert!(
                errors
                    .iter()
                    .any(|error| matches!(error, WorldDataError::BadNumber { what } if what.starts_with(field))),
                "{field}: expected a BadNumber naming it, got {errors:?}"
            );
        }
    }

    #[test]
    fn rejects_bad_names_and_empty_interactions() {
        let mut tuning = valid();
        tuning.interactions.clear();
        assert!(validate(&tuning).contains(&WorldDataError::Empty { what: "interactions" }));
        let mut tuning = valid();
        tuning.presets.insert("bad\u{7}name".to_owned(), CameraPreset { distance_m: 2.0, pivot_height_m: 1.0 });
        assert!(validate(&tuning).iter().any(|e| matches!(e, WorldDataError::BadText { .. })));
        let mut tuning = valid();
        if let Some(spot) = tuning.spots.first_mut() {
            spot.name = String::new();
        }
        assert!(validate(&tuning).iter().any(|e| matches!(e, WorldDataError::BadText { .. })));
    }

    #[test]
    fn valid_file_has_no_errors() {
        assert_eq!(validate(&valid()), Vec::new());
    }
}
