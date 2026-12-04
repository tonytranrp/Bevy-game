//! Asset loading toolkit: the loading plan and the front-end tuning (data), handle tracking,
//! stage operations, typed collections (`bevy_asset_loader` `AssetCollection` derive) and
//! data-file loaders.
//! The rules (stage order, failures, leaving the screen) live in `logic/loading`.

pub mod frontend;
pub mod handles;
pub mod loaders;
pub mod plan;
pub mod stages;
pub mod tracking;

use bevy::prelude::*;

pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((plan::plugin, frontend::plugin, loaders::plugin, tracking::plugin));
    }
}
