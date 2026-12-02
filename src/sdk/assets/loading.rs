//! The two loading stages: Boot -> MainMenu and LoadingGame -> InGame.

use bevy::prelude::*;
use bevy_asset_loader::prelude::*;

use crate::sdk::assets::handles::{character::CharacterManifests, game::GameAssets, ui::UiFonts};
use crate::sdk::schedule::AppState;

pub fn plugin(app: &mut App) {
    app.add_loading_state(
        LoadingState::new(AppState::Boot)
            .continue_to_state(AppState::MainMenu)
            .load_collection::<UiFonts>()
            .load_collection::<CharacterManifests>(),
    )
    .add_loading_state(
        LoadingState::new(AppState::LoadingGame)
            .continue_to_state(AppState::InGame)
            .load_collection::<GameAssets>(),
    );
}
