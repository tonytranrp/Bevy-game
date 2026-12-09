//! Spawning and presentation: what you see on screen.

pub mod audio;
pub mod camera;
pub mod characters;
#[cfg(feature = "dev")]
pub mod diagnostics;
pub mod ui;
pub mod vfx;
pub mod world;

#[cfg(test)]
mod order_handlers_tests;

use bevy::prelude::*;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            world::WorldPlugin,
            characters::CharactersPlugin,
            ui::UiPlugin,
            vfx::plugin,
            audio::plugin,
            camera::plugin,
        ));
        #[cfg(feature = "dev")]
        app.add_plugins(diagnostics::plugin);
    }
}
