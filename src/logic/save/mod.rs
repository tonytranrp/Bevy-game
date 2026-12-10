//! Save games: the save / load orders, their file jobs on the IO task pool, autosaves, and the conversion
//! between the live game and `GameSaveV2`.
//!
//! - `requests.rs`: the `SaveGameRequested` / `LoadGameRequested` handlers, capture, write, read, apply.
//! - `game.rs`: `capture_game` / `apply_game` (world via `logic/world/persist.rs`, the player's spot).
//! - `autosave.rs`: interval and region-arrival autosaves.
//! - `new_game.rs`: the `NewGameRequested` order (the hub's NEW GAME button).
//! - `slots.rs`: the session's game id, who owns each slot, the autosave slot rule, "Play = continue".
//! - policy: `assets/config/save.ron` (`sdk::save::SavePolicy`).
//! - `dev.rs` (`dev` feature): `SENTINEL_AUTO_SAVE_SLOT`, `SENTINEL_AUTO_LOAD_SLOT` for runtime checks.
//!
//! Storage and format: `sdk/save` (envelope, checksum, atomic writes, backups, migrations, `SaveRoot`).
//! Systems run in `GameSet::Logic` after the world rules, in every state (an order always gets an answer).

pub mod autosave;
#[cfg(feature = "dev")]
mod dev;
pub mod game;
pub mod new_game;
pub mod requests;
pub mod slots;

#[cfg(test)]
mod continue_tests;
#[cfg(test)]
mod e2e_tests;
#[cfg(test)]
mod tests;

use bevy::app::OnAppExitSystems;
use bevy::prelude::*;

pub use crate::sdk::save::SavePolicy;
pub use requests::SaveJobs;

use crate::sdk::assets::embedded;
use crate::sdk::save::storage::SaveRoot;
use crate::sdk::schedule::{AppState, GameSet, GameState, WorldSet};

/// The save chain in `Update` (orders, jobs, the continue decision); the app flow runs after it, so Play sees
/// a continue load accepted in the same frame (review R2-3).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SaveSystems;

/// Saving and loading.
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        embedded::install::<SavePolicy>(app);
        app.init_resource::<SaveRoot>()
            .init_resource::<SaveJobs>()
            .init_resource::<autosave::AutosaveClock>()
            .init_resource::<autosave::AutosaveGate>()
            .init_resource::<slots::SaveSession>()
            .init_resource::<slots::SlotDirectory>()
            .add_systems(Startup, slots::start_scan)
            .add_systems(
                Update,
                (
                    slots::poll_scan,
                    slots::continue_latest_save.run_if(in_state(AppState::MainMenu)),
                    autosave::autosave_on_entry,
                    autosave::autosave_on_interval.run_if(in_state(GameState::Playing)),
                    new_game::handle_new_game_requests,
                    requests::handle_load_requests,
                    requests::start_loads,
                    requests::handle_save_requests,
                    requests::start_saves,
                    requests::poll_saves,
                    requests::finish_loads,
                    slots::continue_after_refusal,
                )
                    .chain()
                    .in_set(SaveSystems)
                    .in_set(GameSet::Logic)
                    .after(WorldSet::Travel),
            );
        app.add_systems(Last, requests::finish_saves_on_exit.in_set(OnAppExitSystems))
            .add_observer(new_game::new_game_input);
        #[cfg(feature = "dev")]
        app.add_plugins(dev::plugin);
    }
}
