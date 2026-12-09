//! Asset loading toolkit: the embedded-config loader (`embedded.rs`), the loading plan and the
//! front-end tuning (data), handle tracking, stage operations, typed collections
//! (`bevy_asset_loader` `AssetCollection` derive) and data-file loaders.
//! The rules (stage order, failures, leaving the screen) live in `logic/loading`.

pub mod embedded;
pub mod frontend;
pub mod handles;
pub mod loaders;
pub mod lobby_tuning;
#[cfg(feature = "dev")]
pub mod perf_budget;
pub mod plan;
#[cfg(test)]
mod plan_tests;
pub mod plan_validate;
pub mod stages;
pub mod tracking;
pub mod ui_tuning;

use bevy::prelude::*;

pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((plan::plugin, frontend::plugin, loaders::plugin, tracking::plugin));
        app.add_plugins((ui_tuning::plugin, lobby_tuning::plugin));
        #[cfg(feature = "dev")]
        app.add_plugins(perf_budget::plugin);
    }
}
