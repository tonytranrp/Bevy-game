//! Asset loading (bevy_asset_loader + bevy_common_assets).
//!
//! Each loading state loads one or more asset collections and only moves on
//! when every handle is loaded, so later states can use them without checks.

pub mod handles;
pub mod loaders;
pub mod loading;

use bevy::prelude::*;

pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((loaders::plugin, loading::plugin));
    }
}
