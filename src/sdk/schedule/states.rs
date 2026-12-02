//! App and game states.

use bevy::prelude::*;

/// Top-level app flow. `Boot` moves straight to `InGame` for now; a main menu
/// state slots in between later.
#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Boot,
    InGame,
}

/// Only exists while `AppState::InGame`.
#[derive(SubStates, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum GameState {
    #[default]
    Playing,
    Paused,
}
