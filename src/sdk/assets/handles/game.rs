//! Assets the level needs before play starts (loaded during `AppState::LoadingGame`).
//!
//! The test level is built from code today, so this is empty. Add level models,
//! the cape cloth and audio here; the loading screen waits for all of them.

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

#[derive(AssetCollection, Resource)]
pub struct GameAssets {}
