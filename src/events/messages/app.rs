//! App flow: pause, resume, quit, state changes.

use bevy::prelude::*;

use crate::sdk::schedule::{AppState, GameState};

/// Order: pause the game (Esc, window lost focus, ...).
#[derive(Message, Debug, Clone, Copy)]
pub struct PauseRequested;

/// Order: resume from pause.
#[derive(Message, Debug, Clone, Copy)]
pub struct ResumeRequested;

/// Order: quit the app.
#[derive(Message, Debug, Clone, Copy)]
pub struct QuitRequested;

/// Fact: the app state changed.
#[derive(Message, Debug, Clone, Copy)]
pub struct AppStateChanged {
    pub from: Option<AppState>,
    pub to: Option<AppState>,
}

/// Fact: the game is now paused (game time frozen, gameplay input off).
#[derive(Message, Debug, Clone, Copy)]
pub struct GamePaused {
    pub from: GameState,
}

/// Fact: the game is running again.
#[derive(Message, Debug, Clone, Copy)]
pub struct GameResumed;

/// Order: leave the hub and load the game (sent when the lobby countdown ends).
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayRequested;

/// Order: leave the game and go back to the hub.
#[derive(Message, Debug, Clone, Copy)]
pub struct ReturnToMenuRequested;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadingStage {
    /// Boot -> MainMenu.
    Menu,
    /// LoadingGame -> InGame.
    Game,
}

/// Fact: a loading screen started.
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadingStarted {
    pub stage: LoadingStage,
}

/// Fact: everything for that stage is loaded.
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadingFinished {
    pub stage: LoadingStage,
}
