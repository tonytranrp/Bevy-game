//! Game rules. Owns the gameplay components. Never imports `scene/`.

pub mod character;
pub mod combat;
pub mod frontend;
pub mod interaction;
pub mod loading;
pub mod lobby;
pub mod player;
pub mod rules;
pub mod state;

use bevy::prelude::*;

pub struct LogicPlugin;

impl Plugin for LogicPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            state::StatePlugin,
            lobby::LobbyPlugin,
            player::PlayerPlugin,
            loading::LoadingPlugin,
            frontend::plugin,
        ));
    }
}
