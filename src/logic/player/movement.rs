//! Walking relative to the camera (`MoveBasis`, mixed facing: `logic/camera/facing.rs` turns the
//! body). No gravity or collision yet (the Rapier/Tnua controller replaces this); until then the feet
//! follow the terrain surface (`TerrainQuery`) where there is one, so the Sentinel walks the `TestRegion`.

use bevy::prelude::*;

use crate::events::messages::player::{MovementMode, MovementModeChanged};
use crate::logic::player::components::{
    CurrentMovementMode, MoveBasis, MoveIntent, MovementSettings, Player, PlayerVelocity, WantsSprint,
};
use crate::sdk::terrain::TerrainQuery;

type MoverQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static MoveIntent,
        &'static WantsSprint,
        &'static MovementSettings,
        &'static MoveBasis,
        &'static mut Transform,
        &'static mut CurrentMovementMode,
        &'static mut PlayerVelocity,
    ),
    With<Player>,
>;

/// Pure: the world walk direction (flat, length <= 1) of an intent (x = right, y = forward) relative to
/// a camera with `basis_yaw` (0 = looking north, -Z).
pub fn world_move_direction(intent: Vec2, basis_yaw: f32) -> Vec3 {
    let input = if intent.is_finite() { intent.clamp_length_max(1.0) } else { Vec2::ZERO };
    let rotation = Quat::from_rotation_y(if basis_yaw.is_finite() { basis_yaw } else { 0.0 });
    rotation * Vec3::new(input.x, 0.0, -input.y)
}

pub(super) fn apply_movement(time: Res<Time>, terrain: TerrainQuery, mut players: MoverQuery, mut mode_changed: MessageWriter<MovementModeChanged>) {
    let dt = time.delta_secs();
    for (player, intent, sprint, settings, basis, mut transform, mut current, mut velocity) in &mut players {
        let direction = if basis.locked { Vec3::ZERO } else { world_move_direction(intent.0, basis.yaw) };
        let mode = match (direction == Vec3::ZERO, sprint.0) {
            (true, _) => MovementMode::Idle,
            (false, true) => MovementMode::Sprint,
            (false, false) => MovementMode::Walk,
        };
        if mode != current.0 {
            mode_changed.write(MovementModeChanged { player, from: current.0, to: mode });
            current.0 = mode;
        }
        let speed = if sprint.0 { settings.sprint_speed } else { settings.walk_speed };
        let step = if mode == MovementMode::Idle { Vec3::ZERO } else { direction * speed };
        transform.translation += step * dt;
        if let Some(ground) = terrain.height_at(transform.translation.xz()) {
            transform.translation.y = ground;
        }
        velocity.0 = step;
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
}
