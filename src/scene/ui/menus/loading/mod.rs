//! Loading screens (boot, entering the world). They only read `LoadingProgress`,
//! `LoadingStageState` and loading messages, and send retry / skip / quit orders.
//! They never import other menus; the HUD is not involved.
//!
//! - `boot.rs`, `entering_world.rs`: the two layouts.
//! - `progress_bar.rs`: bar easing, percent, headline, "N / M parts - file".
//! - `checklist.rs`: stage rows and their icons.
//! - `error_panel.rs`: Retry / Skip / Quit when a stage is blocked.
//! - `veil.rs`: fade-out to the veil and fade-in of the next screen.

mod boot;
mod checklist;
mod entering_world;
mod error_panel;
mod progress_bar;
mod veil;

use bevy::prelude::*;

use crate::sdk::schedule::AppState;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        boot::plugin,
        entering_world::plugin,
        progress_bar::plugin,
        checklist::plugin,
        error_panel::plugin,
        veil::plugin,
    ));
}

/// Run condition: a loading screen is showing.
fn in_loading_screen(state: Res<State<AppState>>) -> bool {
    matches!(state.get(), AppState::Boot | AppState::LoadingGame | AppState::LoadingRegion)
}
