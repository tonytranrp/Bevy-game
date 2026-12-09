//! `--features dev` only: measurement tools that drive the running game.
//!
//! - [`perf`]: the performance harness (`SENTINEL_PERF_RUN=1`): camera spots, frame / CPU / GPU
//!   samples against `assets/config/perf_budget.ron`, ablation of terrain / player body
//!   (`perf_ablation`), CSV + RON summary (`perf_report`), then exit.

pub mod perf;
mod perf_ablation;
mod perf_report;

use bevy::prelude::*;

/// Adds the dev measurement tools.
pub fn plugin(app: &mut App) {
    app.add_plugins(perf::plugin);
}
