//! The animation rule of the player's Sentinel: every frame, what the body does (planar speed, grounded,
//! vertical speed, crouching, this frame's landing) advances the pure blend state
//! (`sdk::animation::locomotion`) kept in [`CharacterAnimation`] on the player. The scene layer applies it to
//! the model's animation player; this rule never touches the model.
//!
//! Runs in `GameSet::Logic` after the movement rule (so this frame's `PlayerLanded` is seen) while playing.

use bevy::prelude::*;

use crate::events::messages::player::PlayerLanded;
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
        let impact = landed
            .iter()
            .filter(|landing| landing.player == player)
            .map(|landing| landing.impact_speed)
            .reduce(f32::max);
        let motion = body.and_then(|body| bodies.get(body.0).ok());
        animation.state.step(&locomotion_input(velocity.0, motion, impact), &tuning, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
