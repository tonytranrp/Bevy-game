//! `--features dev` only: measurement tools that drive the running game.
//!
//! - [`perf`]: the performance harness (`SENTINEL_PERF_RUN=1`): camera spots, frame / CPU / GPU
//!   samples against `assets/config/perf_budget.ron`, CSV + RON summary, then exit.

pub mod perf;

use bevy::prelude::*;

/// Adds the dev measurement tools.
pub fn plugin(app: &mut App) {
    app.add_plugins(perf::plugin);
}
