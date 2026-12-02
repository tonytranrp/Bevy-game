//! Data-file loaders.

pub mod parts_manifest;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins(parts_manifest::plugin);
}
