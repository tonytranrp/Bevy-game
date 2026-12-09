//! World content: the front-end stage, the region presentation, the no-region fallback level, lighting, and the
//! world/save/settings feedback toasts.

#[cfg(feature = "dev")]
pub mod dev;
pub mod feedback;
pub mod frontend;
pub mod levels;
pub mod lighting;
pub mod props;
pub mod regions;

use bevy::prelude::*;

use crate::sdk::schedule::GameSet;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            frontend::plugin,
            levels::hub::plugin,
            levels::test_level::plugin,
            lighting::lights::plugin,
            regions::plugin,
        ))
        .add_systems(Update, (feedback::notify_refusals, feedback::notify_persistence).in_set(GameSet::Presentation));
        #[cfg(feature = "dev")]
        app.add_plugins(dev::plugin);
    }
}
