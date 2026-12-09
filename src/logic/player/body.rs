//! The player entity follows its physics body, and the one handler of `PlacePlayerRequested` (contract C1).
//!
//! The body (`sdk::physics::controller`) moves in fixed steps; the player entity is what everything else
//! reads (camera target, `PlayerView.feet`, the shown Sentinel). Every frame, before the game rules, the
//! player's position becomes the body centre interpolated between its last two fixed steps
//! (`Time<Fixed>::overstep_fraction`), minus the feet offset: the controller's ground distance while grounded
//! (so crouching and the landing dip keep the feet on the ground), the float height in the air, smoothed
//! (`body.feet_follow_half_life_s`). The yaw stays the player's own (written by the facing rule).
//!
//! Placement runs in `PostUpdate` before transform propagation, so an order sent anywhere in `Update` (also
//! the frame the player spawns: its commands are applied by then) is handled the same frame. The camera has
//! already solved that frame in `Update`, so the view catches up one frame later (travel cuts the camera
//! anyway: `logic/camera/travel.rs`).

use bevy::prelude::*;

use crate::events::messages::player::{PlacePlayerRequested, PlayerPlaced};
use crate::logic::player::components::{BodyFollow, Player, PlayerBody, PlayerVelocity};
use crate::sdk::camera::pose::yaw_pitch_of;
use crate::sdk::physics::controller::CharacterBody;
use crate::sdk::physics::{BodyTrack, CharacterBodies, CharacterMotion, ControllerTuning};

/// Pure: exponential approach of `current` to `target` with a half-life (s); a zero half-life snaps.
pub fn approach(current: f32, target: f32, half_life_s: f32, dt: f32) -> f32 {
    if half_life_s <= 0.0 || !current.is_finite() {
        return target;
    }
    let keep = 0.5_f32.powf(dt.max(0.0) / half_life_s);
    target + (current - target) * keep
}

/// Pure: the feet offset the shown player aims for: the ground distance while grounded, else the float height.
pub fn wanted_feet_offset(motion: &CharacterMotion, float_height_m: f32) -> f32 {
    match motion.ground_proximity {
        Some(proximity) if motion.grounded && proximity.is_finite() => proximity,
        _ => float_height_m,
    }
}

/// Pure: a placement's facing: the yaw of `rotation` only (no pitch or roll on the body).
pub fn yaw_only(rotation: Quat) -> Quat {
    let (yaw, _) = yaw_pitch_of(rotation * Vec3::NEG_Z);
    Quat::from_rotation_y(if yaw.is_finite() { yaw } else { 0.0 })
}

/// `GameSet::Input` (before the rules): the player shows its body's interpolated position.
pub(super) fn follow_bodies(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    tuning: Res<ControllerTuning>,
    mut players: Query<(&PlayerBody, &mut Transform, &mut BodyFollow), With<Player>>,
    bodies: Query<(&BodyTrack, &CharacterMotion)>,
) {
    let fraction = fixed.overstep_fraction();
    for (body, mut transform, mut follow) in &mut players {
        let Ok((track, motion)) = bodies.get(body.0) else { continue };
        let wanted = wanted_feet_offset(motion, tuning.body.float_height_m());
        follow.feet_offset_m =
            approach(follow.feet_offset_m, wanted, tuning.body.feet_follow_half_life_s, time.delta_secs());
        let feet = track.interpolate(fraction) - Vec3::Y * follow.feet_offset_m;
        if transform.translation != feet {
            transform.translation = feet;
        }
    }
}

/// `PostUpdate` (before propagation): the one handler of `PlacePlayerRequested`.
pub(super) fn handle_place_requests(
    mut orders: MessageReader<PlacePlayerRequested>,
    mut players: Query<
        (&mut Transform, Option<&PlayerBody>, Option<&mut BodyFollow>, &mut PlayerVelocity),
        (With<Player>, Without<CharacterBody>),
    >,
    mut bodies: CharacterBodies,
    mut placed: MessageWriter<PlayerPlaced>,
) {
    for order in orders.read() {
        let Ok((mut transform, body, follow, mut velocity)) = players.get_mut(order.player) else {
            warn!("PlacePlayerRequested for {}: not a player, ignored", order.player);
            continue;
        };
        let at =
            Transform { translation: order.at.translation, rotation: yaw_only(order.at.rotation), scale: Vec3::ONE };
        if !at.translation.is_finite() {
            warn!("PlacePlayerRequested for {}: non-finite position {}, ignored", order.player, at.translation);
            continue;
        }
        if let Some(body) = body
            && !bodies.place(body.0, at.translation)
        {
            warn!(
                "PlacePlayerRequested for {}: its body {} is not a character body; only the player moved",
                order.player, body.0
            );
        }
        if let Some(mut follow) = follow {
            follow.feet_offset_m = bodies.float_height();
        }
        transform.translation = at.translation;
        transform.rotation = at.rotation;
        velocity.0 = Vec3::ZERO;
        placed.write(PlayerPlaced { player: order.player, at });
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn approach_halves_per_half_life() {
        assert!((approach(1.0, 0.0, 0.1, 0.1) - 0.5).abs() < 1e-6);
        crate::utils::testing::assert_exact_eq!(approach(1.0, 0.0, 0.0, 0.1), 0.0, "no smoothing");
        crate::utils::testing::assert_exact_eq!(approach(f32::NAN, 2.0, 0.1, 0.1), 2.0);
        crate::utils::testing::assert_exact_eq!(approach(1.0, 3.0, 0.1, 0.0), 1.0, "no time, no change");
    }

    #[test]
    fn feet_offset_uses_the_ground_only_when_grounded() {
        let grounded = CharacterMotion { grounded: true, ground_proximity: Some(0.9), ..default() };
        crate::utils::testing::assert_exact_eq!(wanted_feet_offset(&grounded, 1.05), 0.9);
        let air = CharacterMotion { grounded: false, ground_proximity: None, ..default() };
        crate::utils::testing::assert_exact_eq!(wanted_feet_offset(&air, 1.05), 1.05);
    }

    #[test]
    fn placement_keeps_only_the_yaw() {
        let tilted = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.2);
        let yaw = yaw_only(tilted);
        assert!((yaw - Quat::from_rotation_y(FRAC_PI_2)).length() < 1e-5, "{yaw}");
        assert!((yaw_only(Quat::IDENTITY) - Quat::IDENTITY).length() < 1e-6);
    }
}
