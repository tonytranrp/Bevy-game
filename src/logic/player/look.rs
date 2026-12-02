//! Mouse/stick look: yaw turns the body, pitch tilts the head.

use bevy::prelude::*;

use crate::logic::player::components::{HeadFilter, LookIntent, LookSettings, Player};

pub(super) fn apply_look(
    mut bodies: Query<(&LookIntent, &LookSettings, &mut Transform), With<Player>>,
    mut heads: Query<(&ChildOf, &mut Transform), HeadFilter>,
) {
    // Mouse delta is already the whole motion since last frame: NOT scaled by
    // delta time (the gamepad binding scales itself to match).
    for (intent, settings, mut body) in &mut bodies {
        if intent.x != 0.0 {
            let (yaw, _, _) = body.rotation.to_euler(EulerRot::YXZ);
            body.rotation = Quat::from_rotation_y(yaw - intent.x * settings.sensitivity.x);
        }
    }

    for (child_of, mut head) in &mut heads {
        let Ok((intent, settings, _)) = bodies.get(child_of.parent()) else {
            continue;
        };
        if intent.y == 0.0 {
            continue;
        }
        let invert = if settings.invert_y { -1.0 } else { 1.0 };
        let (_, pitch, _) = head.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - intent.y * settings.sensitivity.y * invert)
            .clamp(-settings.pitch_limit, settings.pitch_limit);
        head.rotation = Quat::from_rotation_x(pitch);
    }
}
