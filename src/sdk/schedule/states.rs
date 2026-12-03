//! App and game states.
//!
//! ```text
//! Boot ──(menu assets loaded)──► MainMenu ──(everyone ready, countdown ends)──► LoadingGame
//!   ▲                               ▲                                               │
//!   │                               └──────────(Main menu button in pause)──────────┤
//!   │                                                                     (game assets loaded)
//!   │                                                                               ▼
//!   └──────────────────────────────────────────────────────────────────────────  InGame
//! ```

use bevy::prelude::*;

/// Top-level app flow.
#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    /// Loads what the main menu needs (fonts, manifests, armour parts, cape cloth) behind the boot loading screen.
    #[default]
    Boot,
    /// The hub / ready screen: the character showcase and the lobby.
    MainMenu,
    /// Loads the level and gameplay assets, behind a loading screen.
    LoadingGame,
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
