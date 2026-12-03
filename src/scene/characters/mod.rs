//! Character spawning.

pub mod player;
pub mod sentinel;

use bevy::prelude::*;

pub struct CharactersPlugin;

impl Plugin for CharactersPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((player::plugin, sentinel::assembly::plugin, sentinel::frontend::plugin));
    }
}
