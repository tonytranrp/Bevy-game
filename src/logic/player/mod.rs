//! Player rules and the player toolkit.
//!
//! Input (or later AI, replays, network) writes *intents* on the player; the systems here turn
//! intents into movement. Look and zoom drive the third-person camera (`logic/camera`), which also
//! owns the facing rule (which way the body turns).

pub mod components;
mod input;
pub mod movement;
pub mod query;
mod view;

use bevy::{ecs::lifecycle::Despawn, prelude::*};

use crate::events::messages::player::PlayerDespawned;
use crate::sdk::camera::CameraSet;
use crate::sdk::schedule::{GameSet, GameState};

pub use components::Player;
pub use query::PlayerQuery;

/// Player movement, after the facing rule.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerMovementSet;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(GameState::Playing);
        app.add_observer(report_despawn)
            .add_systems(Update, input::read_gameplay_actions.in_set(GameSet::Input).run_if(playing.clone()))
            .add_systems(Update, movement::apply_movement.in_set(PlayerMovementSet).in_set(GameSet::Logic).run_if(playing))
            .add_systems(Update, view::update_view.after(CameraSet::Effects).in_set(GameSet::Presentation));
    }
}

fn report_despawn(despawn: On<Despawn<Player>>, mut despawned: MessageWriter<PlayerDespawned>) {
    despawned.write(PlayerDespawned { player: despawn.entity });
}
