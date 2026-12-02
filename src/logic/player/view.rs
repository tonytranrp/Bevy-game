//! Keeps `PlayerView` (feet, eye, forward, aim, ...) up to date.
//! Computed from local transforms so it is correct this frame, not last frame.

use bevy::prelude::*;

use crate::logic::player::components::{HeadFilter, Player, PlayerView};

pub(super) fn update_view(
    mut bodies: Query<(&Transform, &mut PlayerView), With<Player>>,
    heads: Query<(&ChildOf, &Transform), HeadFilter>,
) {
    for (child_of, head) in &heads {
        let Ok((body, mut view)) = bodies.get_mut(child_of.parent()) else {
            continue;
        };
        let look = body.rotation * head.rotation;
        let (yaw, _, _) = body.rotation.to_euler(EulerRot::YXZ);
        let (_, pitch, _) = head.rotation.to_euler(EulerRot::YXZ);
        *view = PlayerView {
            feet: body.translation,
            eye: body.translation + body.rotation * head.translation,
            forward: (body.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or_zero(),
            aim: look * Vec3::NEG_Z,
            right: body.rotation * Vec3::X,
            up: Vec3::Y,
            yaw,
            pitch,
        };
    }
}
