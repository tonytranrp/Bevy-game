//! The animation rule of the player's Sentinel: every frame, what the body does (planar speed, grounded,
//! vertical speed, crouching, this frame's landing) advances the pure blend state
//! (`sdk::animation::locomotion`) kept in [`CharacterAnimation`] on the player. The scene layer applies it to
//! the model's animation player; this rule never touches the model.
//!
//! Runs in `GameSet::Logic` after the movement rule (so this frame's `PlayerLanded` is seen) while playing.

use bevy::prelude::*;

use crate::events::messages::player::{LandingTier, PlayerLanded};

/// Real gravity (m/s^2): a landing's speed is shown as if the drop fell under it (the controller's extra fall
/// gravity makes the measured impact speeds unreal, traversal research s3.4).
const REAL_G: f32 = 9.81;

/// Pure: the speed a landing is shown with: the measured impact, at most what the drop gives under real gravity.
pub fn landing_speed(landing: &PlayerLanded) -> f32 {
    let real = (2.0 * REAL_G * landing.drop_height_m.max(0.0)).sqrt();
    landing.impact_speed.min(real)
}
use crate::logic::player::PlayerMovementSet;
use crate::logic::player::components::{Player, PlayerBody, PlayerVelocity};
use crate::sdk::animation::config::CharacterTuning;
use crate::sdk::animation::locomotion::{LocomotionInput, LocomotionState};
use crate::sdk::assets::embedded::install;
use crate::sdk::physics::CharacterMotion;
use crate::sdk::schedule::{GameSet, GameState};

/// The Sentinel's blend state (on the player).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct CharacterAnimation {
    pub state: LocomotionState,
    /// Planar acceleration (m/s^2, world), smoothed: what the body leans into.
    pub accel: Vec3,
    /// This frame's landing impact speed (m/s), if any (the presentation dips the body).
    pub landed: Option<f32>,
    last_velocity: Option<Vec3>,
}

/// Half-life (s) of the acceleration estimate: the controller's velocity moves in fixed steps, so the raw
/// per-frame difference is noisy.
const ACCEL_HALF_LIFE_S: f32 = 0.08;

/// Pure: the next smoothed planar acceleration from the last and the current velocity.
pub fn smoothed_accel(previous: Vec3, last: Option<Vec3>, velocity: Vec3, dt: f32) -> Vec3 {
    let Some(last) = last.filter(|_| dt > 0.0 && velocity.is_finite()) else { return Vec3::ZERO };
    let raw = (velocity - last).with_y(0.0) / dt;
    if !raw.is_finite() {
        return previous;
    }
    let keep = 0.5_f32.powf(dt / ACCEL_HALF_LIFE_S);
    raw + (previous - raw) * keep
}

/// Installs the tuning and schedules [`update_animation`].
pub fn plugin(app: &mut App) {
    if !app.world().contains_resource::<CharacterTuning>() {
        install::<CharacterTuning>(app);
    }
    app.add_systems(
        Update,
        update_animation.in_set(GameSet::Logic).after(PlayerMovementSet).run_if(in_state(GameState::Playing)),
    );
}

/// Pure: the blend input from the player's velocity and its body's motion (no body: always grounded).
pub fn locomotion_input(velocity: Vec3, motion: Option<&CharacterMotion>, landed: Option<f32>) -> LocomotionInput {
    let grounded = motion.is_none_or(|motion| motion.grounded || motion.held);
    LocomotionInput {
        speed: velocity.with_y(0.0).length(),
        grounded,
        vertical_speed: velocity.y,
        crouching: motion.is_some_and(|motion| motion.crouching),
        landed,
    }
}

/// `GameSet::Logic`, after movement.
pub fn update_animation(
    time: Res<Time>,
    tuning: Res<CharacterTuning>,
    mut landings: MessageReader<PlayerLanded>,
    mut players: Query<(Entity, &PlayerVelocity, Option<&PlayerBody>, &mut CharacterAnimation), With<Player>>,
    bodies: Query<&CharacterMotion>,
) {
    let landed: Vec<PlayerLanded> = landings.read().copied().collect();
    for (player, velocity, body, mut animation) in &mut players {
        let mine = || landed.iter().filter(|landing| landing.player == player);
        // The dip takes every landing; the land clip only Medium and harder ones (traversal research s3.4: a light
        // landing, the robot's own 1.1 m jump, is an additive dip only).
        let impact = mine().map(landing_speed).reduce(f32::max);
        let clip_impact =
            mine().filter(|landing| landing.tier >= LandingTier::Medium).map(landing_speed).reduce(f32::max);
        let motion = body.and_then(|body| bodies.get(body.0).ok());
        let dt = time.delta_secs();
        animation.state.step(&locomotion_input(velocity.0, motion, clip_impact), &tuning, dt);
        animation.accel = smoothed_accel(animation.accel, animation.last_velocity, velocity.0, dt);
        animation.last_velocity = Some(velocity.0);
        animation.landed = impact;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acceleration_is_planar_and_smoothed() {
        assert_eq!(smoothed_accel(Vec3::ZERO, None, Vec3::X, 0.016), Vec3::ZERO, "first frame: none");
        let mut a = Vec3::ZERO;
        let mut v = Vec3::ZERO;
        for _ in 0..60 {
            let next = v + Vec3::new(0.0, 5.0, -3.6) / 60.0;
            a = smoothed_accel(a, Some(v), next, 1.0 / 60.0);
            v = next;
        }
        assert!((a - Vec3::NEG_Z * 3.6).length() < 0.05, "settles on the planar part: {a}");
    }

    #[test]
    fn input_from_the_body() {
        let air = CharacterMotion { grounded: false, crouching: false, ..default() };
        let input = locomotion_input(Vec3::new(3.0, -2.0, 4.0), Some(&air), Some(6.0));
        crate::utils::testing::assert_exact_eq!(input.speed, 5.0, "planar only");
        assert!(!input.grounded);
        crate::utils::testing::assert_exact_eq!(input.vertical_speed, -2.0);
        assert_eq!(input.landed, Some(6.0));
        let held = CharacterMotion { held: true, ..default() };
        assert!(locomotion_input(Vec3::ZERO, Some(&held), None).grounded, "a held body shows standing");
        assert!(locomotion_input(Vec3::ZERO, None, None).grounded, "no body: kinematic walk on the ground");
        let crouch = CharacterMotion { grounded: true, crouching: true, ..default() };
        assert!(locomotion_input(Vec3::ZERO, Some(&crouch), None).crouching);
    }
}
