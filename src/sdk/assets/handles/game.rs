//! Assets the level needs before play starts (loaded by the "Entering the world"
//! screen's `world` stage, during `AppState::LoadingGame`).
//!
//! The test level is built from code today, so this is empty. Add level models and
//! audio here (the cape cloth loads during Boot); the loading screen waits for all of them.

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

#[derive(AssetCollection, Resource)]
pub struct GameAssets {}

impl crate::sdk::assets::handles::CollectionHandles for GameAssets {
    fn handles(&self) -> Vec<UntypedHandle> {
        Vec::new()
    }
}
