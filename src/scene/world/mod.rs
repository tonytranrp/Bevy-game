//! World content.

#[cfg(feature = "dev")]
pub mod dev;
pub mod frontend;
pub mod levels;
pub mod lighting;
pub mod props;
pub mod regions;

use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            frontend::plugin,
            levels::hub::plugin,
            levels::test_level::plugin,
            lighting::lights::plugin,
        ));
        #[cfg(feature = "dev")]
        app.add_plugins(dev::plugin);
    }
}
