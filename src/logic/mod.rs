//! Game rules. Owns the gameplay components. Never imports `scene/`.

pub mod audio;
pub mod camera;
pub mod character;
pub mod chemistry;
pub mod combat;
pub mod energy;
pub mod frontend;
pub mod input;
pub mod interaction;
pub mod loading;
pub mod lobby;
pub mod player;
pub mod rules;
pub mod save;
pub mod settings;
pub mod state;
pub mod time_weather;
pub mod world;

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
            input::plugin,
            audio::plugin,
        ))
        .add_plugins((
            world::WorldRulesPlugin,
            time_weather::TimeWeatherPlugin,
            energy::EnergyPlugin,
            chemistry::ChemistryPlugin,
            camera::CameraRulesPlugin,
            save::SavePlugin,
            settings::SettingsPersistencePlugin,
        ));
    }
}
