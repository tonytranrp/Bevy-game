//! Loading-screen rules: runs the stages of the active loading screen (from the
//! loading plan), applies the failure policy, reports every step as a message and
//! asks to leave when done. The UI only reads `LoadingProgress` / `LoadingStageState`.
//!
//! Files: `run.rs` (screen begin/end and phases), `stages.rs` (stage entities),
//! `requests.rs` (retry / skip orders), `progress.rs` (the UI summary),
//! `policy.rs` (pure rules), `input.rs` (error-panel keys).

mod input;
mod policy;
mod progress;
mod requests;
mod run;
mod stages;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use policy::ascii_only;
pub use progress::{ItemCounts, LoadingProgress};
pub use run::{ActiveLoading, LoadingPhase};
pub use stages::{LoadingStageState, StageStatus};

use crate::sdk::schedule::GameSet;

/// The loading runner. `app_state` orders its flow handler after this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoadingSystems;

/// Runs the loading screens (`AppState::Boot`, `AppState::LoadingGame` and `AppState::LoadingRegion`).
pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, LoadingSystems.in_set(GameSet::Logic))
            .add_plugins((run::plugin, input::plugin))
            .add_systems(
                Update,
                (
                    stages::start_ready_stages,
                    stages::update_running_stages,
                    requests::handle_loading_requests,
                    requests::resume_retries,
                    progress::update_loading_progress,
                    run::advance_loading_phase,
                )
                    .chain()
                    .in_set(LoadingSystems)
                    .run_if(resource_exists::<run::ActiveLoading>),
            );
    }
}
