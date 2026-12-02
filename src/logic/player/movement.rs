//! Walking on the ground plane, relative to where the body faces.
//! (No gravity or collision yet: the Rapier/Tnua controller replaces this.)

use bevy::prelude::*;

use crate::events::messages::player::{MovementMode, MovementModeChanged};
use crate::logic::player::components::{
    CurrentMovementMode, MoveIntent, MovementSettings, Player, WantsSprint,
};

type MoverQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static MoveIntent,
        &'static WantsSprint,
        &'static MovementSettings,
        &'static mut Transform,
        &'static mut CurrentMovementMode,
    ),
    With<Player>,
>;

pub(super) fn apply_movement(
    time: Res<Time>,
    mut players: MoverQuery,
    mut mode_changed: MessageWriter<MovementModeChanged>,
) {
    let dt = time.delta_secs();
    for (player, intent, sprint, settings, mut transform, mut current) in &mut players {
        let input = intent.clamp_length_max(1.0);
        let mode = match (input == Vec2::ZERO, sprint.0) {
            (true, _) => MovementMode::Idle,
            (false, true) => MovementMode::Sprint,
            (false, false) => MovementMode::Walk,
        };
        if mode != current.0 {
            mode_changed.write(MovementModeChanged { player, from: current.0, to: mode });
            current.0 = mode;
        }
        if mode == MovementMode::Idle {
            continue;
        }

        let speed = if sprint.0 { settings.sprint_speed } else { settings.walk_speed };
        // The body only yaws, so these are already flat; drop y anyway for safety.
        let forward = transform.forward().with_y(0.0).normalize_or_zero();
        let right = transform.right().with_y(0.0).normalize_or_zero();
        transform.translation += (forward * input.y + right * input.x) * speed * dt;
    }
}
