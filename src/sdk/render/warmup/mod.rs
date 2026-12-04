//! Render pipeline warm-up (PLANNED STAGE, off by default).
//!
//! Bevy compiles render pipelines on demand, when an entity using a material first
//! becomes visible to a camera. A loading stage of kind `PipelineWarmup` waits until
//! no pipeline is compiling for a few frames, so the next screen has no pop-in or hitch.
//!
//! How it works (pattern of Bevy 0.20.1 `examples/showcase/loading_screen.rs`):
//! - `sdk::assets::stages::start_stage` inserts [`RenderPipelineStatus`] in the main
//!   world; its presence switches [`probe_pipelines`] on. Removing it switches it off.
//! - [`probe_pipelines`] runs in the render sub-app's `ExtractSchedule` and writes the
//!   counts into the main world through `ResMut<MainWorld>` (no atomics, so the 0.20
//!   `chain_weak` render ordering does not matter). Extract runs before `Render`, so
//!   the counts lag one frame; the gate's confirm frames absorb that.
//! - [`PipelineGate`] (on the stage entity) turns new samples into Ready / `TimedOut`.
//!   Hard shader errors are counted in `failed` (Bevy drops them from the waiting
//!   list, so `waiting == 0` alone would hide them); they are logged, never blocking.
//!
//! To switch on:
//! 1. set `enabled: true` on a `pipelines` stage (`kind: PipelineWarmup(..)`) in
//!    `assets/config/loading_plan.ron`;
//! 2. make sure the content to warm up is *visible* to a camera with the same camera
//!    components (HDR, MSAA, tonemapping, prepasses) and light types as the target
//!    screen: pipeline keys include those view bits (see the loading plan, Section 10);
//! 3. run `cargo run --release` and read the runner's completion log line.

use bevy::prelude::*;
use bevy::render::{
    ExtractSchedule, MainWorld, RenderApp,
    render_resource::{CachedPipelineState, PipelineCache},
};

use crate::utils::math::cast::u32_to_f32;

/// Pipeline counts seen by the render world. Present only while a warm-up stage runs.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct RenderPipelineStatus {
    /// Pipelines in the cache.
    pub total: u32,
    /// Queued or compiling (`PipelineCache::waiting_pipelines`).
    pub waiting: u32,
    /// Compiled and usable.
    pub ready: u32,
    /// Hard shader errors; these are not counted as waiting.
    pub failed: u32,
    /// Increments once per extract, so readers can count frames.
    pub samples: u64,
}

/// Outcome of one gate check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateResult {
    /// Still compiling, or not enough quiet samples yet.
    Waiting,
    /// Nothing compiled for `confirm_frames` new samples.
    Ready,
    /// `max_wait_secs` passed; the stage completes anyway (with a warning).
    TimedOut,
}

/// Per warm-up stage: "waiting == 0 for `confirm_frames` new samples".
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct PipelineGate {
    /// Quiet samples needed.
    pub confirm_frames: u32,
    /// Give up after this many real seconds.
    pub max_wait_secs: f32,
    /// Real time the stage started.
    pub started_at_secs: f32,
    /// New samples in a row with nothing waiting.
    pub quiet_samples: u32,
    /// `RenderPipelineStatus::samples` of the last sample counted.
    pub last_sample: u64,
}

impl PipelineGate {
    /// A gate that starts counting now.
    pub fn new(confirm_frames: u32, max_wait_secs: f32, now_secs: f32) -> Self {
        Self {
            confirm_frames,
            max_wait_secs,
            started_at_secs: now_secs,
            quiet_samples: 0,
            last_sample: 0,
        }
    }

    /// Pure: feed the latest status; only new samples count.
    pub fn observe(&mut self, status: &RenderPipelineStatus, now_secs: f32) -> GateResult {
        if status.samples != self.last_sample {
            self.last_sample = status.samples;
            self.quiet_samples = if status.waiting == 0 {
                self.quiet_samples.saturating_add(1)
            } else {
                0
            };
        }
        if self.quiet_samples >= self.confirm_frames {
            GateResult::Ready
        } else if now_secs - self.started_at_secs >= self.max_wait_secs {
            GateResult::TimedOut
        } else {
            GateResult::Waiting
        }
    }

    /// Progress inside the stage: ready / max(total, 1). Rough but never above 1.
    pub fn fraction(status: &RenderPipelineStatus) -> f32 {
        (u32_to_f32(status.ready) / u32_to_f32(status.total.max(1))).clamp(0.0, 1.0)
    }
}

/// Adds [`probe_pipelines`] to the render sub-app. Without a render app (headless
/// tests) this does nothing.
pub fn plugin(app: &mut App) {
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(ExtractSchedule, probe_pipelines);
    }
}

/// Render world, `ExtractSchedule`: copies the pipeline cache counts into the main
/// world's [`RenderPipelineStatus`]. No-op while that resource is absent.
pub fn probe_pipelines(mut main_world: ResMut<MainWorld>, cache: Res<PipelineCache>) {
    let Some(mut status) = main_world.get_resource_mut::<RenderPipelineStatus>() else {
        return;
    };
    let (mut total, mut ready, mut failed) = (0u32, 0u32, 0u32);
    for pipeline in cache.pipelines() {
        total = total.saturating_add(1);
        match &pipeline.state {
            CachedPipelineState::Ok(_) => ready = ready.saturating_add(1),
            CachedPipelineState::Err(_) => failed = failed.saturating_add(1),
            CachedPipelineState::Queued | CachedPipelineState::Creating(_) => {}
        }
    }
    let waiting = u32::try_from(cache.waiting_pipelines().count()).unwrap_or(u32::MAX);
    status.total = total;
    status.waiting = waiting;
    status.ready = ready;
    status.failed = failed;
    status.samples = status.samples.wrapping_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    fn status(waiting: u32, samples: u64) -> RenderPipelineStatus {
        RenderPipelineStatus { total: 10, waiting, ready: 10 - waiting, failed: 0, samples }
    }

    #[test]
    fn pipeline_gate_needs_new_quiet_samples() {
        let mut gate = PipelineGate::new(3, 20.0, 1.0);
        // No sample yet (samples == last_sample == 0): nothing counts.
        assert_eq!(gate.observe(&status(0, 0), 1.0), GateResult::Waiting);
        assert_eq!(gate.observe(&status(0, 1), 1.1), GateResult::Waiting);
        // The same sample seen again does not count twice.
        assert_eq!(gate.observe(&status(0, 1), 1.2), GateResult::Waiting);
        assert_eq!(gate.observe(&status(0, 1), 1.3), GateResult::Waiting);
        assert_eq!(gate.quiet_samples, 1);
        assert_eq!(gate.observe(&status(0, 2), 1.4), GateResult::Waiting);
        // A sample with pipelines waiting resets the count.
        assert_eq!(gate.observe(&status(2, 3), 1.5), GateResult::Waiting);
        assert_eq!(gate.quiet_samples, 0);
        assert_eq!(gate.observe(&status(0, 4), 1.6), GateResult::Waiting);
        assert_eq!(gate.observe(&status(0, 5), 1.7), GateResult::Waiting);
        assert_eq!(gate.observe(&status(0, 6), 1.8), GateResult::Ready);

        // Timeout while still compiling.
        let mut slow = PipelineGate::new(5, 2.0, 10.0);
        assert_eq!(slow.observe(&status(4, 1), 11.0), GateResult::Waiting);
        assert_eq!(slow.observe(&status(4, 2), 12.0), GateResult::TimedOut);

        assert_exact_eq!(PipelineGate::fraction(&status(5, 1)), 0.5);
        assert_exact_eq!(PipelineGate::fraction(&RenderPipelineStatus::default()), 0.0);
    }
}
