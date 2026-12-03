//! `assets/<Region>/manifest.json`: the list of character parts in a region.

use bevy::prelude::*;
use bevy_common_assets::json::JsonAssetPlugin;
use serde::Deserialize;

/// One region's part list (Arms, Legs, Body, Cape).
#[derive(Asset, TypePath, Debug, Deserialize)]
#[serde(transparent)]
pub struct PartsManifest(pub Vec<PartEntry>);

/// One part. The manifests hold more fields; only these are read.
#[derive(Debug, Clone, Deserialize)]
pub struct PartEntry {
    pub object_name: String,
    /// Path relative to the region folder, e.g. `Left/01_Shoulder/Left_01_Shoulder.gltf`.
    pub file: String,
    /// Pivot in glTF space (y up), metres. Used to reveal parts feet first.
    #[serde(default)]
    pub pivot_gltf_yup: Option<[f32; 3]>,
}

pub fn plugin(app: &mut App) {
    // Typed handles pick this loader, so other `.json` assets can get their own.
    app.add_plugins(JsonAssetPlugin::<PartsManifest>::new(&["json"]));
}
