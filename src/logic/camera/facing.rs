//! Mixed facing (plan s1): while exploring the camera orbits freely and the Sentinel turns toward
//! where it walks; while aiming (or interacting / inspecting) it strafes, facing the camera's direction.
//! Cameras that take the walk input themselves (the dev free camera) or own the view (cinematic, photo)
//! lock the body. The walk intent is always relative to the camera (`MoveBasis`).

use bevy::prelude::*;

use crate::logic::player::components::{MoveBasis, MoveIntent, Player};
use crate::logic::player::movement::world_move_direction;
use crate::sdk::camera::pose::{angle_delta, wrap_angle, yaw_pitch_of};
use crate::sdk::camera::{CameraBrain, CameraModeKind, CameraTuning};

/// How the body turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacingRule {
    /// Turn toward the walk direction (exploring).
    FreeOrbit,
    /// Face the camera's direction (aiming, interacting).
    Strafe,
    /// Do not move or turn (the camera uses the walk input, or a shot owns the view).
    Locked,
}

/// Pure: the rule for the live camera mode.
pub fn facing_rule(mode: Option<CameraModeKind>) -> FacingRule {
    match mode {
        Some(CameraModeKind::Aim | CameraModeKind::Interaction | CameraModeKind::Inspect) => FacingRule::Strafe,
        Some(
            CameraModeKind::DevFree | CameraModeKind::Cinematic | CameraModeKind::Photo | CameraModeKind::AuthoredShot,
        ) => FacingRule::Locked,
        Some(
            CameraModeKind::ThirdPersonOrbit
            | CameraModeKind::Traversal
            | CameraModeKind::Framing
            | CameraModeKind::Fixed,
        )
        | None => FacingRule::FreeOrbit,
    }
}

/// Pure: `current` yaw turned toward `target` by at most `max_step` radians (the short way).
pub fn turn_towards(current: f32, target: f32, max_step: f32) -> f32 {
    let delta = angle_delta(current, target);
    let step = max_step.max(0.0);
    wrap_angle(current + delta.clamp(-step, step))
}

/// Pure: the body's new yaw under `rule`, from its yaw, the camera yaw and the walk intent.
pub fn facing_yaw(rule: FacingRule, body_yaw: f32, camera_yaw: f32, intent: Vec2, max_step: f32) -> f32 {
    match rule {
        FacingRule::Locked => body_yaw,
        FacingRule::Strafe => turn_towards(body_yaw, camera_yaw, max_step),
        FacingRule::FreeOrbit => {
            let direction = world_move_direction(intent, camera_yaw);
            if direction == Vec3::ZERO { body_yaw } else { turn_towards(body_yaw, yaw_pitch_of(direction).0, max_step) }
        }
    }
}

/// Stick magnitude below which a basis hold ends, and how far (radians) the stick may turn while held
/// (`Design/Research/06_game_feel_and_input_response.md` s4.3).
const HOLD_RELEASE_STICK: f32 = 0.1;
const HOLD_RELEASE_TURN_RAD: f32 = 8.0 * std::f32::consts::PI / 180.0;

/// Pure: the walk basis yaw and the hold after this frame. A cut or a blend (`changing`) while the stick is held
/// keeps the previous yaw, so the walk direction does not swing with the camera; the hold ends when the stick
/// is released or turned.
pub fn basis_yaw(previous: &MoveBasis, camera_yaw: f32, intent: Vec2, changing: bool) -> (f32, Option<(f32, f32)>) {
    let pushing = intent.is_finite() && intent.length() >= HOLD_RELEASE_STICK;
    let stick = if pushing { intent.x.atan2(intent.y) } else { 0.0 };
    match previous.hold {
        Some((yaw, held_stick)) if pushing && angle_delta(held_stick, stick).abs() <= HOLD_RELEASE_TURN_RAD => {
            (yaw, Some((yaw, held_stick)))
        }
        None if changing && pushing => (previous.yaw, Some((previous.yaw, stick))),
        _ => (camera_yaw, None),
    }
}

/// `GameSet::Logic`, before movement: the walk basis is the camera's yaw (the brain's last output, held
/// across cuts and blends, see [`basis_yaw`]); the body turns by the rule.
pub fn apply_facing(
    time: Res<Time>,
    tuning: Res<CameraTuning>,
    brains: Query<&CameraBrain>,
    mut cuts: MessageReader<crate::events::messages::camera::CameraCutHappened>,
    mut players: Query<(&MoveIntent, &mut MoveBasis, &mut Transform), With<Player>>,
) {
    let cut = cuts.read().count() > 0;
    let brain = brains.iter().next();
    let changing = cut || brain.is_some_and(|brain| brain.blend.is_some() || brain.cut_requested);
    let camera_yaw = brain.and_then(|brain| brain.output).map(|pose| pose.yaw_pitch().0);
    let rule = facing_rule(brain.and_then(|brain| brain.live_kind));
    let max_step = tuning.facing.turn_rate_deg_s.to_radians() * time.delta_secs();
    for (intent, mut basis, mut transform) in &mut players {
        let (body_yaw, _) = yaw_pitch_of(transform.rotation * Vec3::NEG_Z);
        let camera_yaw = camera_yaw.unwrap_or(body_yaw);
        let (walk_yaw, hold) = basis_yaw(&basis, camera_yaw, intent.0, changing);
        let wanted = MoveBasis { yaw: walk_yaw, locked: rule == FacingRule::Locked, hold };
        if *basis != wanted {
            *basis = wanted;
        }
        let yaw = facing_yaw(rule, body_yaw, walk_yaw, intent.0, max_step);
        if angle_delta(body_yaw, yaw).abs() > 1e-6 {
            transform.rotation = Quat::from_rotation_y(yaw);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::*;

    #[test]
    fn rules_per_mode() {
        assert_eq!(facing_rule(Some(CameraModeKind::ThirdPersonOrbit)), FacingRule::FreeOrbit);
        assert_eq!(facing_rule(Some(CameraModeKind::Aim)), FacingRule::Strafe);
        assert_eq!(facing_rule(Some(CameraModeKind::Inspect)), FacingRule::Strafe);
        assert_eq!(facing_rule(Some(CameraModeKind::DevFree)), FacingRule::Locked);
        assert_eq!(facing_rule(None), FacingRule::FreeOrbit);
    }

    #[test]
    fn the_basis_holds_across_a_cut_until_the_stick_moves() {
        let before = MoveBasis { yaw: 0.0, locked: false, hold: None };
        // Cut to a camera facing west (yaw +90) while running north: keep north.
        let (kept_yaw, kept_hold) = basis_yaw(&before, FRAC_PI_2, Vec2::Y, true);
        crate::utils::testing::assert_exact_eq!(kept_yaw, 0.0);
        assert!(kept_hold.is_some());
        let held = MoveBasis { yaw: kept_yaw, locked: false, hold: kept_hold };
        // Stick still forward (5 deg off): still held.
        let slight = Vec2::new(5f32.to_radians().sin(), 5f32.to_radians().cos());
        crate::utils::testing::assert_exact_eq!(basis_yaw(&held, FRAC_PI_2, slight, false).0, 0.0);
        // Turned by 20 deg: released, the camera's yaw again.
        let turned = Vec2::new(20f32.to_radians().sin(), 20f32.to_radians().cos());
        assert_eq!(basis_yaw(&held, FRAC_PI_2, turned, false), (FRAC_PI_2, None));
        // Released stick: the camera's yaw.
        assert_eq!(basis_yaw(&held, FRAC_PI_2, Vec2::ZERO, false), (FRAC_PI_2, None));
        // No cut, nothing held: the camera's yaw.
        assert_eq!(basis_yaw(&before, 1.0, Vec2::Y, false), (1.0, None));
    }

    #[test]
    fn turning() {
        assert!((turn_towards(0.0, 1.0, 0.25) - 0.25).abs() < 1e-6);
        assert!((turn_towards(0.0, 0.1, 0.25) - 0.1).abs() < 1e-6, "lands exactly");
        assert!(turn_towards(PI - 0.1, -PI + 0.1, 0.05).abs() > 3.0, "short way across the seam");
    }

    #[test]
    fn explore_turns_toward_the_walk_direction_and_aim_strafes() {
        // Camera looks north (yaw 0); walking right (east) turns the body toward yaw -90.
        let yaw = facing_yaw(FacingRule::FreeOrbit, 0.0, 0.0, Vec2::X, 10.0);
        assert!((yaw + FRAC_PI_2).abs() < 1e-5);
        // Standing still: the body keeps its heading while the camera orbits.
        assert!((facing_yaw(FacingRule::FreeOrbit, 0.7, 2.0, Vec2::ZERO, 10.0) - 0.7).abs() < 1e-6);
        // Aiming: the body faces the camera direction whatever the walk direction.
        assert!((facing_yaw(FacingRule::Strafe, 0.0, 1.2, Vec2::X, 10.0) - 1.2).abs() < 1e-6);
        assert!((facing_yaw(FacingRule::Locked, 0.3, 1.2, Vec2::X, 10.0) - 0.3).abs() < 1e-6);
    }
}
