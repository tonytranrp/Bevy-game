//! `CameraSet::Input`: the player's intents -> the brain's [`RigInput`] (look in radians with the
//! player's sensitivity and inversion, zoom steps, the followed transform, movement state, wind).

use bevy::prelude::*;

use super::mode_rules::AimHeld;
use crate::events::messages::player::MovementMode;
use crate::logic::player::components::{
    CameraIntent, CurrentMovementMode, LookIntent, MoveIntent, Player, PlayerVelocity, WantsSprint,
};
use crate::logic::time_weather::WindState;
use crate::sdk::camera::{CameraFollow, MovementState, RigInput};
use crate::sdk::settings::CameraSettings;

/// Pure: the camera's view of a movement mode.
pub fn movement_state(mode: MovementMode) -> MovementState {
    match mode {
        MovementMode::Idle | MovementMode::Crouch => MovementState::Idle,
        MovementMode::Walk | MovementMode::Run => MovementState::Walk,
        MovementMode::Sprint => MovementState::Sprint,
        MovementMode::Air | MovementMode::Slide => MovementState::Air,
        // Close to a wall and slow: the camera treats it like standing.
        MovementMode::Climb => MovementState::Idle,
    }
}

type PlayerInputs<'a> = (
    &'a Transform,
    &'a LookIntent,
    &'a CameraIntent,
    &'a MoveIntent,
    &'a WantsSprint,
    &'a CurrentMovementMode,
    &'a PlayerVelocity,
);

/// Builds the `RigInput` of every brain from the player it follows.
pub fn collect_rig_input(
    time: Res<Time>,
    settings: Res<CameraSettings>,
    wind: Option<Res<WindState>>,
    mut aim: ResMut<AimHeld>,
    players: Query<PlayerInputs, With<Player>>,
    mut brains: Query<(&mut RigInput, &CameraFollow)>,
) {
    let mut aiming = false;
    for (mut rig, follow) in &mut brains {
        let Ok((transform, look, camera, moving, sprint, mode, velocity)) = players.get(follow.0) else { continue };
        aiming |= camera.aim;
        *rig = RigInput {
            look: settings.look_radians(look.0),
            zoom: camera.zoom,
            move_input: moving.0,
            target: *transform,
            target_velocity: velocity.0,
            movement: movement_state(mode.0),
            sprint: sprint.0,
            recenter: camera.pressed.recenter,
            switch_shoulder: camera.pressed.switch_shoulder,
            wind_speed_mps: wind.as_ref().map_or(0.0, |wind| wind.speed_mps),
            dt: time.delta_secs(),
        };
    }
    if aim.0 != aiming {
        aim.0 = aiming;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_mapping() {
        assert_eq!(movement_state(MovementMode::Idle), MovementState::Idle);
        assert_eq!(movement_state(MovementMode::Crouch), MovementState::Idle);
        assert_eq!(movement_state(MovementMode::Walk), MovementState::Walk);
        assert_eq!(movement_state(MovementMode::Run), MovementState::Walk, "the camera treats both alike");
        assert_eq!(movement_state(MovementMode::Sprint), MovementState::Sprint);
        assert_eq!(movement_state(MovementMode::Air), MovementState::Air);
    }
}
