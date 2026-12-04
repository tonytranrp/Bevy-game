//! Field of view: zoom requests change `FovSettings`; the camera follows.

use bevy::prelude::*;

use crate::events::messages::player::{FovChanged, FovStepRequested};
use crate::logic::player::components::{FovSettings, Player};
use crate::sdk::camera::rigs::first_person::WorldModelCamera;

pub(super) fn apply_fov_steps(
    mut steps: MessageReader<FovStepRequested>,
    mut players: Query<&mut FovSettings, With<Player>>,
    mut changed: MessageWriter<FovChanged>,
) {
    for step in steps.read() {
        let Ok(mut fov) = players.get_mut(step.player) else {
            continue;
        };
        // > 0 zooms in = narrower field of view.
        let new = (fov.world_degrees - step.steps * fov.step_degrees).clamp(fov.min_degrees, fov.max_degrees);
        if fov.reborrow().map_unchanged(|fov| &mut fov.world_degrees).set_if_neq(new) {
            changed.write(FovChanged { player: step.player, fov_degrees: new });
        }
    }
}

/// Presentation: copy the setting onto the world camera's projection.
pub(super) fn sync_camera_fov(
    players: Query<&FovSettings, (With<Player>, Changed<FovSettings>)>,
    mut cameras: Query<&mut Projection, With<WorldModelCamera>>,
) {
    let Some(fov) = players.iter().next() else {
        return;
    };
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.fov = fov.world_degrees.to_radians();
        }
    }
}
