//! Data-file loaders (JSON via bevy_common_assets).

pub mod cloth_spec;
pub mod parts_manifest;

use bevy::prelude::*;

/// Registers the JSON loaders. Both use ".json": typed loads pick the loader by type.
/// An untyped load (e.g. bevy_asset_loader's derived `load`) picks the loader
/// registered last, so `PartsManifest` is registered last to keep untyped manifest
/// loads working; stages use typed loads (`handles::CollectionHandles`).
pub fn plugin(app: &mut App) {
    app.add_plugins((cloth_spec::plugin, parts_manifest::plugin));
}
