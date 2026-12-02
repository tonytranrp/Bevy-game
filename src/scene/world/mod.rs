//! World content.

pub mod levels;
pub mod lighting;
pub mod props;

use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((levels::hub::plugin, levels::test_level::plugin, lighting::lights::plugin));
    }
}
