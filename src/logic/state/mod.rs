//! State rules: booting into the game, pausing, resuming, quitting.
//! (The state *types* are in `sdk::schedule::states`.)

mod app_state;
mod pause;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((app_state::plugin, pause::plugin));
    }
}
