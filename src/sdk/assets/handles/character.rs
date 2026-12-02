//! The character's part manifests (loaded during `AppState::Boot`).

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

use crate::sdk::assets::loaders::parts_manifest::PartsManifest;

#[derive(AssetCollection, Resource)]
pub struct CharacterManifests {
    #[asset(path = "Arms/manifest.json")]
    pub arms: Handle<PartsManifest>,
    #[asset(path = "Legs/manifest.json")]
    pub legs: Handle<PartsManifest>,
    #[asset(path = "Body/manifest.json")]
    pub body: Handle<PartsManifest>,
    #[asset(path = "Cape/manifest.json")]
    pub cape: Handle<PartsManifest>,
}

impl CharacterManifests {
    /// `(region folder, manifest)` pairs, in a fixed order.
    pub fn regions(&self) -> [(&'static str, &Handle<PartsManifest>); 4] {
        [("Arms", &self.arms), ("Legs", &self.legs), ("Body", &self.body), ("Cape", &self.cape)]
    }
}
