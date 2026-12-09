//! Diagnostics maths: summary statistics over frame samples (`stats.rs`) and performance budgets
//! with PASS / FAIL / N/A verdicts (`budget.rs`). Pure, Bevy-free; used by the dev perf harness
//! (`scene/diagnostics`, `SENTINEL_PERF_RUN=1`) with the numbers of `assets/config/perf_budget.ron`.
//! Compiled for tests and the `dev` feature only (nothing else measures yet).

#[cfg(any(test, feature = "dev"))]
pub mod budget;
#[cfg(any(test, feature = "dev"))]
pub mod stats;
