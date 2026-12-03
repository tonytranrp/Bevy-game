//! App and game states.
//!
//! ```text
//! Boot ──(loaded, any key)──► MainMenu ──(everyone ready, countdown ends)──► LoadingGame
//!                                ▲                                               │
//!                                └──────────(Main menu button in pause)──────────┤
//!                                                                      (game assets loaded)
//!                                                                                ▼
//!                                                                             InGame ◄──┐
//!                                                              (region travel)   │      │ (region loaded)
//!                                                                                └─► LoadingRegion
//! MainMenu has HubIntro: Cinematic (after Boot) -> Ready; the return trip enters Ready directly.
//! FrontEnd (computed) = Boot or MainMenu: it scopes the shared front-end elements.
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
    /// Loads another region after a teleport-device travel order, behind the "Entering <region>" screen.
    /// Left for `InGame` again; everything scoped to `InGame` and to the old region is despawned on the way.
    LoadingRegion,
}

/// The lobby's intro. Only exists while `AppState::MainMenu`.
///
/// `logic/state` picks the value in the same frame as entering `MainMenu` (a pending
/// `NextState` is taken by the sub-state when its parent appears): `Cinematic` after the boot
/// hand-off, `Ready` on the return trip from the game.
#[derive(SubStates, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::MainMenu)]
pub enum HubIntro {
    /// The boot -> lobby cinematic plays; lobby input is off (no skip).
    Cinematic,
    /// The lobby is interactive.
    #[default]
    Ready,
}

/// The front end (boot screen and lobby): one set of shared elements lives through both.
///
/// Computed from `AppState`. `ALLOW_SAME_STATE_TRANSITIONS` is off, so going from `Boot` to
/// `MainMenu` does not exit and re-enter `FrontEnd` (its entities survive the hand-off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrontEnd;

impl ComputedStates for FrontEnd {
    type SourceStates = AppState;

    const ALLOW_SAME_STATE_TRANSITIONS: bool = false;

    fn compute(app: AppState) -> Option<Self> {
        matches!(app, AppState::Boot | AppState::MainMenu).then_some(Self)
    }
}

/// Only exists while `AppState::InGame`.
#[derive(SubStates, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum GameState {
    #[default]
    Playing,
    Paused,
}
