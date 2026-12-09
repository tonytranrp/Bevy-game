//! The movement rule: walk intents (relative to the camera, `MoveBasis`; mixed facing in
//! `logic/camera/facing.rs` turns the body first) become the character controller's command
//! (`sdk::physics::CharacterCommand`: planar velocity, jump, crouch). The controller (bevy-tnua over Rapier,
//! fixed steps) does gravity, slopes, steps and collisions; this rule reads its result back: the movement
//! mode, `PlayerVelocity`, and the `PlayerJumped` / `PlayerLanded` facts (from the controller's counters, so
//! frames with zero or several physics steps report every jump and landing exactly once).
//!
//! A player without a physics body (headless rigs and tests) walks kinematically on its transform at the
//! same speeds, with no gravity or collision.

use bevy::prelude::*;

use crate::events::messages::player::{MovementMode, MovementModeChanged, PlayerJumped, PlayerLanded};
use crate::logic::player::components::{
    CurrentMovementMode, MoveBasis, MoveIntent, Player, PlayerBody, PlayerVelocity, ReportedMotion, WantsCrouch,
    WantsJump, WantsSprint,
};
use crate::sdk::physics::{CharacterCommand, CharacterMotion, ControllerTuning};

type MoverQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        (&'static MoveIntent, &'static WantsSprint, &'static mut WantsJump, &'static WantsCrouch, &'static MoveBasis),
        Option<&'static PlayerBody>,
        &'static mut Transform,
        &'static mut CurrentMovementMode,
        &'static mut PlayerVelocity,
        &'static mut ReportedMotion,
    ),
    With<Player>,
>;

/// The facts the movement rule may send.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct MovementFacts<'w> {
    modes: MessageWriter<'w, MovementModeChanged>,
    jumped: MessageWriter<'w, PlayerJumped>,
    landed: MessageWriter<'w, PlayerLanded>,
}

/// Pure: the world walk direction (flat, length <= 1) of an intent (x = right, y = forward) relative to
/// a camera with `basis_yaw` (0 = looking north, -Z).
pub fn world_move_direction(intent: Vec2, basis_yaw: f32) -> Vec3 {
    let input = if intent.is_finite() { intent.clamp_length_max(1.0) } else { Vec2::ZERO };
    let rotation = Quat::from_rotation_y(if basis_yaw.is_finite() { basis_yaw } else { 0.0 });
    rotation * Vec3::new(input.x, 0.0, -input.y)
}

/// Pure: the speed (m/s) at full stick for the held buttons. Crouching wins over sprinting.
pub fn target_speed(tuning: &ControllerTuning, sprint: bool, crouch: bool) -> f32 {
    match (crouch, sprint) {
        (true, _) => tuning.walk.crouch_speed_mps,
        (false, true) => tuning.walk.sprint_speed_mps,
        (false, false) => tuning.walk.walk_speed_mps,
    }
}

/// Pure: the movement mode from what the controller reports and what the player asks for.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "four independent facts of one frame; a struct would only rename them"
)]
pub fn movement_mode(airborne: bool, crouching: bool, moving: bool, sprint: bool) -> MovementMode {
    match (airborne, crouching, moving, sprint) {
        (true, ..) => MovementMode::Air,
        (false, true, ..) => MovementMode::Crouch,
        (false, false, false, _) => MovementMode::Idle,
        (false, false, true, true) => MovementMode::Sprint,
        (false, false, true, false) => MovementMode::Walk,
    }
}

/// `GameSet::Logic`, `PlayerMovementSet` (after facing).
pub(super) fn drive_movement(
    time: Res<Time>,
    tuning: Res<ControllerTuning>,
    mut players: MoverQuery,
    mut bodies: Query<(&mut CharacterCommand, &CharacterMotion)>,
    mut facts: MovementFacts,
) {
    let dt = time.delta_secs();
    for (
        player,
        (intent, sprint, mut jump, crouch, basis),
        body,
        mut transform,
        mut current,
        mut velocity,
        mut reported,
    ) in &mut players
    {
        let direction = if basis.locked { Vec3::ZERO } else { world_move_direction(intent.0, basis.yaw) };
        let wanted = direction * target_speed(&tuning, sprint.0, crouch.0);
        let moving = direction != Vec3::ZERO;
        let mode = if let Some((mut command, motion)) = body.and_then(|body| bodies.get_mut(body.0).ok()) {
            let next = CharacterCommand {
                velocity: wanted,
                jump_held: jump.held && !basis.locked,
                jump_pressed: command.jump_pressed || (jump.pressed && !basis.locked),
                crouch: crouch.0 && !basis.locked,
                ..*command
            };
            if *command != next {
                *command = next;
            }
            velocity.set_if_neq(PlayerVelocity(motion.velocity));
            report_counts(player, motion, &mut reported, &mut facts);
            movement_mode(!motion.grounded && !motion.held, motion.crouching, moving, sprint.0)
        } else {
            transform.translation += wanted * dt;
            velocity.set_if_neq(PlayerVelocity(wanted));
            movement_mode(false, false, moving, sprint.0)
        };
        jump.pressed = false;
        if mode != current.0 {
            facts.modes.write(MovementModeChanged { player, from: current.0, to: mode });
            current.0 = mode;
        }
    }
}

/// Sends one `PlayerJumped` per new jump and one `PlayerLanded` per new landing. Several landings within one
/// frame (only possible below a few fps) all carry the last landing's impact speed.
fn report_counts(player: Entity, motion: &CharacterMotion, reported: &mut ReportedMotion, facts: &mut MovementFacts) {
    for _ in reported.jumps..motion.jumps {
        facts.jumped.write(PlayerJumped { player });
    }
    for _ in reported.landings..motion.landings {
        facts.landed.write(PlayerLanded { player, impact_speed: motion.last_landing_speed });
    }
    let counts = ReportedMotion { jumps: motion.jumps, landings: motion.landings };
    if *reported != counts {
        *reported = counts;
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn intent_is_relative_to_the_camera() {
        assert!((world_move_direction(Vec2::Y, 0.0) - Vec3::NEG_Z).length() < 1e-6, "forward = north");
        assert!((world_move_direction(Vec2::X, 0.0) - Vec3::X).length() < 1e-6, "right = east");
        // Camera looking west (yaw +90): forward goes west.
        assert!((world_move_direction(Vec2::Y, FRAC_PI_2) - Vec3::NEG_X).length() < 1e-6);
        assert!((world_move_direction(Vec2::new(3.0, 4.0), 0.0).length() - 1.0).abs() < 1e-6);
        assert_eq!(world_move_direction(Vec2::splat(f32::NAN), 0.0), Vec3::ZERO);
        assert_eq!(world_move_direction(Vec2::ZERO, 1.0), Vec3::ZERO);
    }

    #[test]
    fn speeds_and_modes() {
        let tuning = ControllerTuning::fallback();
        crate::utils::testing::assert_exact_eq!(target_speed(&tuning, false, false), tuning.walk.walk_speed_mps);
        crate::utils::testing::assert_exact_eq!(target_speed(&tuning, true, false), tuning.walk.sprint_speed_mps);
        crate::utils::testing::assert_exact_eq!(
            target_speed(&tuning, true, true),
            tuning.walk.crouch_speed_mps,
            "crouch wins"
        );
        assert_eq!(movement_mode(true, true, true, true), MovementMode::Air);
        assert_eq!(movement_mode(false, true, true, true), MovementMode::Crouch);
        assert_eq!(movement_mode(false, false, false, true), MovementMode::Idle);
        assert_eq!(movement_mode(false, false, true, true), MovementMode::Sprint);
        assert_eq!(movement_mode(false, false, true, false), MovementMode::Walk);
    }
}
