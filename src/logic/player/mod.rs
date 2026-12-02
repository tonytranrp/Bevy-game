//! Player rules and the player toolkit.
//!
//! Input (or later AI, replays, network) writes *intents* on the player;
//! the systems here turn intents into movement, look and FOV changes.

pub mod components;
mod fov;
mod input;
mod look;
mod movement;
pub mod query;
mod view;

use bevy::{ecs::lifecycle::Despawn, prelude::*};

use crate::events::messages::player::PlayerDespawned;
use crate::sdk::schedule::{GameSet, GameState};

pub use components::{FovSettings, Player, PlayerHead};
pub use query::PlayerQuery;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(GameState::Playing);
        app.add_observer(report_despawn)
            .add_systems(Update, input::read_gameplay_actions.in_set(GameSet::Input).run_if(playing.clone()))
            .add_systems(
                Update,
                (look::apply_look, movement::apply_movement, fov::apply_fov_steps, view::update_view)
                    .chain()
                    .in_set(GameSet::Logic)
                    .run_if(playing),
            )
            .add_systems(Update, fov::sync_camera_fov.in_set(GameSet::Presentation));
    }
}

fn report_despawn(despawn: On<Despawn<Player>>, mut despawned: MessageWriter<PlayerDespawned>) {
    despawned.write(PlayerDespawned { player: despawn.entity });
}
