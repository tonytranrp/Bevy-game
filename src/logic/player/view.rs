//! Keeps `PlayerView` (feet, eye, forward, aim, ...) up to date: from the body, and from the game
//! camera's brain pose for the eye and aim (third person; the pose before shake, so effects never bend
//! the aim). Runs after the camera stages, so it is this frame's camera.

use bevy::prelude::*;

use crate::logic::player::components::{Player, PlayerView};
use crate::sdk::camera::CameraBrain;
use crate::sdk::camera::pose::yaw_pitch_of;

pub(super) fn update_view(mut bodies: Query<(&Transform, &mut PlayerView), With<Player>>, brains: Query<&CameraBrain>) {
    let camera = brains.iter().find_map(|brain| brain.output);
    for (body, mut view) in &mut bodies {
        let forward = (body.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let (yaw, _) = yaw_pitch_of(forward);
        let (eye, aim) = camera.map_or((body.translation, forward), |pose| (pose.position, pose.forward()));
        let (_, pitch) = yaw_pitch_of(aim);
        *view = PlayerView {
            feet: body.translation,
            eye,
            forward,
            aim,
            right: body.rotation * Vec3::X,
            up: Vec3::Y,
            yaw,
            pitch,
        };
    }
}
