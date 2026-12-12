//! Player rules and the player toolkit.
//!
//! Input (or later AI, replays, network) writes *intents* on the player; the systems here turn intents
//! into the character controller's command and read its result back. Look and zoom drive the third-person
//! camera (`logic/camera`), which also owns the facing rule (which way the body turns).
//!
//! Frame order: `GameSet::Input`: actions -> intents, and the player follows its physics body
//! ([`body`]); `GameSet::Logic`: facing (camera rules), then [`PlayerMovementSet`] (movement rule);
//! `PostUpdate`: `PlacePlayerRequested` (before transform propagation). The physics itself runs in
//! `FixedUpdate` (`sdk::physics`).

pub mod body;
pub mod climb;
pub mod components;
mod input;
pub mod movement;
pub mod query;
pub mod slide;
pub mod stamina;
#[cfg(test)]
mod tests;
pub mod traversal;
mod view;

use bevy::transform::TransformSystems;
use bevy::{ecs::lifecycle::Despawn, prelude::*};

use crate::events::messages::player::PlayerDespawned;
use crate::sdk::assets::embedded::install;
use crate::sdk::camera::CameraSet;
use crate::sdk::physics::ControllerTuning;
use crate::sdk::schedule::{GameSet, GameState};

pub use components::Player;
pub use query::PlayerQuery;

/// Player movement, after the facing rule.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerMovementSet;

/// The placement handler (`PostUpdate`, before transform propagation).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerPlacementSet;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<ControllerTuning>() {
            install::<ControllerTuning>(app);
        }
        if !app.is_plugin_added::<crate::logic::character::CharacterPlugin>() {
            app.add_plugins(crate::logic::character::CharacterPlugin);
        }
        let playing = in_state(GameState::Playing);
        app.add_observer(report_despawn)
            .configure_sets(PostUpdate, PlayerPlacementSet.before(TransformSystems::Propagate))
            .add_systems(
                Update,
                (input::read_gameplay_actions, body::follow_bodies).in_set(GameSet::Input).run_if(playing.clone()),
            )
            .add_systems(
                Update,
                (traversal::start_mantles, climb::update_climbing, slide::update_slides, movement::drive_movement)
                    .chain()
                    .in_set(PlayerMovementSet)
                    .in_set(GameSet::Logic)
                    .run_if(playing),
            )
            .add_systems(Update, view::update_view.after(CameraSet::Effects).in_set(GameSet::Presentation))
            .add_systems(PostUpdate, body::handle_place_requests.in_set(PlayerPlacementSet));
    }
}

fn report_despawn(despawn: On<Despawn<Player>>, mut despawned: MessageWriter<PlayerDespawned>) {
    despawned.write(PlayerDespawned { player: despawn.entity });
}
