//! Stage entities of the active loading screen: starting stages whose dependencies are
//! resolved, following their assets, and applying the failure policy.

use std::collections::HashSet;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::loading::{
    LoadingAssetFailed, LoadingStageCompleted, LoadingStageFailed, LoadingStageRetrying, LoadingStageStarted,
    StageFailure,
};
use crate::sdk::assets::plan::{FailurePolicy, LoadingScreenId, StageKind, StagePlan};
use crate::sdk::assets::stages::{StageStartError, finish_stage, start_stage};
use crate::sdk::assets::tracking::{ItemStatus, TrackedAssets, TrackedSummary};
use crate::sdk::render::warmup::{GateResult, PipelineGate, RenderPipelineStatus};
use crate::sdk::terrain::prebuild::{GateState, PrebuiltRoots, TerrainBuildGate};

use super::policy::{self, FailureOutcome};
use super::run::{ActiveLoading, LoadingPhase};

/// Runtime state of one stage of the active loading screen (one entity per enabled
/// stage, despawned when the loading state exits). Only `logic::loading` writes it.
#[derive(Component, Debug, Clone)]
pub struct LoadingStageState {
    pub screen: LoadingScreenId,
    pub id: String,
    pub label: String,
    pub headline: String,
    /// Position in the plan (checklist order).
    pub order: u16,
    pub weight: f32,
    pub kind: StageKind,
    pub after: Vec<String>,
    pub policy: FailurePolicy,
    pub show_in_checklist: bool,
    pub show_item_counts: bool,
    pub status: StageStatus,
    /// Automatic attempts used since the last manual retry.
    pub attempts: u32,
    /// Stalls so far (never reset): each doubles the stall timeout (`policy::stall_timeout`).
    pub stalls: u32,
    /// 0.0..=1.0 for this stage.
    pub fraction: f32,
    /// Real time the stage first started (for `LoadingStageCompleted::secs`).
    pub started_at_secs: Option<f32>,
    /// Real time the stage last entered `Running` (start, automatic or manual retry).
    /// The stall timeout counts from here, so time spent waiting is never a stall.
    pub resumed_at_secs: Option<f32>,
}

/// Where a stage is in its lifecycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StageStatus {
    /// Waiting for the stages in `after`.
    Pending,
    /// Loading (or waiting for pipelines).
    Running,
    /// Failed; tries again automatically at `resume_at_secs` (real time).
    RetryWaiting {
        resume_at_secs: f32,
    },
    /// Failed and out of automatic retries: the player decides.
    Blocked(StageFailure),
    Completed,
    /// The player skipped it; its fallback is in place.
    Skipped,
}

impl StageStatus {
    /// Completed or skipped: later stages may start.
    pub fn is_resolved(self) -> bool {
        matches!(self, Self::Completed | Self::Skipped)
    }
}

impl LoadingStageState {
    /// A pending stage from its plan entry; `order` is its position in the plan.
    pub fn from_plan(screen: LoadingScreenId, order: u16, plan: &StagePlan) -> Self {
        Self {
            screen,
            id: plan.id.clone(),
            label: plan.label.clone(),
            headline: plan.headline.clone(),
            order,
            weight: plan.weight,
            kind: plan.kind.clone(),
            after: plan.after.clone(),
            policy: plan.failure,
            show_in_checklist: plan.show_in_checklist,
            show_item_counts: plan.show_item_counts,
            status: StageStatus::Pending,
            attempts: 0,
            stalls: 0,
            fraction: 0.0,
            started_at_secs: None,
            resumed_at_secs: None,
        }
    }

    /// Marks the stage as running from `now_secs` (first start or a retry).
    pub(super) fn resume(&mut self, now_secs: f32) {
        self.status = StageStatus::Running;
        self.started_at_secs.get_or_insert(now_secs);
        self.resumed_at_secs = Some(now_secs);
    }
}

/// Starts every pending stage whose dependencies are completed or skipped.
pub(super) fn start_ready_stages(
    mut commands: Commands,
    time: Res<Time<Real>>,
    active: Res<ActiveLoading>,
    mut stages: Query<(Entity, &mut LoadingStageState)>,
    mut started: MessageWriter<LoadingStageStarted>,
) {
    if active.phase == LoadingPhase::Fatal {
        return;
    }
    let spawned: HashSet<String> = stages.iter().map(|(_, stage)| stage.id.clone()).collect();
    let resolved: HashSet<String> =
        stages.iter().filter(|(_, stage)| stage.status.is_resolved()).map(|(_, stage)| stage.id.clone()).collect();
    let now = time.elapsed_secs();
    for (entity, mut stage) in &mut stages {
        if stage.status != StageStatus::Pending || !policy::deps_resolved(&stage.after, &resolved, &spawned) {
            continue;
        }
        commands.queue(start_stage(entity, stage.kind.clone(), now));
        stage.resume(now);
        debug!("loading stage {} started", stage.id);
        started.write(LoadingStageStarted { screen: stage.screen, stage: entity, id: stage.id.clone() });
    }
}

/// The message writers [`update_running_stages`] needs, in one parameter.
#[derive(SystemParam)]
pub(super) struct StageWriters<'w> {
    pub completed: MessageWriter<'w, LoadingStageCompleted>,
    pub failed: MessageWriter<'w, LoadingStageFailed>,
    pub retrying: MessageWriter<'w, LoadingStageRetrying>,
    pub asset_failed: MessageWriter<'w, LoadingAssetFailed>,
}

/// Counts of a stage's tracked assets, read from the items themselves (the summary
/// lags one frame behind a freshly inserted list).
#[derive(Debug, Clone, Copy)]
struct ItemTally {
    total: u32,
    loaded: u32,
    failed: u32,
}

impl ItemTally {
    fn of(tracked: &TrackedAssets) -> Self {
        let mut tally = Self { total: 0, loaded: 0, failed: 0 };
        for item in &tracked.0 {
            tally.total = tally.total.saturating_add(1);
            match item.status {
                ItemStatus::Loaded => tally.loaded = tally.loaded.saturating_add(1),
                ItemStatus::Failed(_) => tally.failed = tally.failed.saturating_add(1),
                ItemStatus::Loading => {}
            }
        }
        tally
    }

    fn loading(self) -> u32 {
        self.total.saturating_sub(self.loaded).saturating_sub(self.failed)
    }
}

/// What happened to a running stage this frame.
enum Outcome {
    /// Still working.
    Continue,
    /// Done; `items` assets were tracked.
    Completed { items: u32 },
    /// Failed; the policy decides between retry and block.
    Failed(StageFailure),
    /// Could not start: blocked at once (retrying the start is the player's call).
    CannotStart,
}

/// Follows every running stage: progress, completion, failures and stalls.
pub(super) fn update_running_stages(
    mut commands: Commands,
    time: Res<Time<Real>>,
    active: Res<ActiveLoading>,
    pipelines: Option<Res<RenderPipelineStatus>>,
    mut stages: Query<(
        Entity,
        &mut LoadingStageState,
        Option<&mut TrackedAssets>,
        Option<&TrackedSummary>,
        Option<&StageStartError>,
        Option<&mut PipelineGate>,
        Option<&mut TerrainBuildGate>,
    )>,
    prebuilt: PrebuiltRoots,
    mut out: StageWriters,
) {
    let now = time.elapsed_secs();
    for (entity, mut stage, tracked, summary, start_error, gate, terrain) in &mut stages {
        if stage.status != StageStatus::Running {
            continue;
        }
        let outcome = if let Some(error) = start_error {
            error!("loading stage {} cannot start: {}", stage.id, error.0);
            Outcome::CannotStart
        } else if let Some(mut tracked) = tracked {
            report_new_asset_failures(active.screen, entity, &stage, &mut tracked, &mut out.asset_failed);
            follow_assets(&mut stage, &tracked, summary, now)
        } else if let Some(mut gate) = gate {
            follow_pipelines(&mut stage, &mut gate, pipelines.as_deref(), now)
        } else if let Some(mut terrain) = terrain {
            follow_terrain(&mut stage, &mut terrain, &prebuilt, now)
        } else if stage.kind == StageKind::Stub {
            Outcome::Completed { items: 0 }
        } else {
            // The start command has not inserted its data yet.
            Outcome::Continue
        };

        match outcome {
            Outcome::Continue => {}
            Outcome::Completed { items } => {
                if matches!(stage.kind, StageKind::Collections(_)) {
                    commands.queue(finish_stage(stage.kind.clone()));
                }
                stage.status = StageStatus::Completed;
                stage.fraction = 1.0;
                let secs = now - stage.started_at_secs.unwrap_or(now);
                debug!("loading stage {} completed ({items} items, {secs:.2} s)", stage.id);
                out.completed.write(LoadingStageCompleted {
                    screen: active.screen,
                    stage: entity,
                    id: stage.id.clone(),
                    items,
                    secs,
                });
            }
            Outcome::CannotStart => block(active.screen, entity, &mut stage, StageFailure::MissingInput, &mut out),
            Outcome::Failed(failure) => match policy::on_failure(stage.attempts, &stage.policy, now) {
                FailureOutcome::Retry { resume_at_secs } => {
                    stage.attempts = stage.attempts.saturating_add(1);
                    stage.status = StageStatus::RetryWaiting { resume_at_secs };
                    warn!(
                        "loading stage {} failed ({failure:?}); retry {} of {} in {} s",
                        stage.id, stage.attempts, stage.policy.auto_retries, stage.policy.retry_delay_secs
                    );
                    out.retrying.write(LoadingStageRetrying {
                        screen: active.screen,
                        stage: entity,
                        id: stage.id.clone(),
                        attempt: stage.attempts.saturating_add(1),
                        delay_secs: stage.policy.retry_delay_secs,
                    });
                }
                FailureOutcome::Block => block(active.screen, entity, &mut stage, failure, &mut out),
            },
        }
    }
}

/// Puts a stage in `Blocked` and tells the error panel.
fn block(
    screen: LoadingScreenId,
    entity: Entity,
    stage: &mut LoadingStageState,
    failure: StageFailure,
    out: &mut StageWriters,
) {
    stage.status = StageStatus::Blocked(failure);
    error!("loading stage {} blocked: {failure:?}", stage.id);
    out.failed.write(LoadingStageFailed {
        screen,
        stage: entity,
        id: stage.id.clone(),
        failure,
        attempts: stage.attempts,
        can_skip: stage.policy.skippable,
    });
}

/// One `LoadingAssetFailed` per item that failed since the last frame.
fn report_new_asset_failures(
    screen: LoadingScreenId,
    entity: Entity,
    stage: &LoadingStageState,
    tracked: &mut Mut<TrackedAssets>,
    writer: &mut MessageWriter<LoadingAssetFailed>,
) {
    // Read first, so the list is only marked changed when a flag is cleared.
    if !tracked.0.iter().any(|item| item.newly_failed) {
        return;
    }
    for item in tracked.0.iter_mut().filter(|item| item.newly_failed) {
        item.newly_failed = false;
        let error = match &item.status {
            ItemStatus::Failed(error) => error.clone(),
            ItemStatus::Loading | ItemStatus::Loaded => String::new(),
        };
        warn!("loading stage {}: {} failed: {error}", stage.id, item.path);
        writer.write(LoadingAssetFailed {
            screen,
            stage: entity,
            id: stage.id.clone(),
            path: item.path.clone(),
            error,
            attempt: stage.attempts.saturating_add(1),
        });
    }
}

/// Asset stages: fraction, completion, failure once nothing is loading, stall timeout.
fn follow_assets(
    stage: &mut Mut<LoadingStageState>,
    tracked: &TrackedAssets,
    summary: Option<&TrackedSummary>,
    now: f32,
) -> Outcome {
    let tally = ItemTally::of(tracked);
    let fraction = policy::stage_fraction(tally.loaded, tally.total);
    stage.reborrow().map_unchanged(|stage| &mut stage.fraction).set_if_neq(fraction);
    if tally.loaded == tally.total {
        return Outcome::Completed { items: tally.total };
    }
    if tally.failed > 0 && tally.loading() == 0 {
        return Outcome::Failed(StageFailure::AssetsFailed { failed: tally.failed });
    }
    let last_change = summary.map_or(0.0, |summary| summary.last_change_secs);
    let running_since = stage.resumed_at_secs.unwrap_or(now);
    let timeout = policy::stall_timeout(&stage.policy, stage.stalls);
    if policy::is_stalled(last_change, running_since, now, timeout) {
        stage.stalls = stage.stalls.saturating_add(1);
        return Outcome::Failed(StageFailure::Stalled { secs: timeout });
    }
    Outcome::Continue
}

/// Terrain built behind the screen (`sdk::terrain::prebuild`): progress from the build (every new mesh resets
/// the stall timer), done when the ground is ready. A failed build completes too, with a warning: the
/// arrival replaces it by the placeholder ground, as without this stage.
fn follow_terrain(
    stage: &mut Mut<LoadingStageState>,
    gate: &mut Mut<TerrainBuildGate>,
    prebuilt: &PrebuiltRoots,
    now: f32,
) -> Outcome {
    let status = prebuilt.status(gate.region.as_deref());
    match gate.observe(status, now) {
        GateState::Nothing | GateState::Ready => return Outcome::Completed { items: 0 },
        GateState::Failed => {
            warn!("loading stage {}: the terrain build failed; the arrival uses the placeholder ground", stage.id);
            return Outcome::Completed { items: 0 };
        }
        GateState::Building { fraction, .. } => {
            let fraction = fraction.max(stage.fraction);
            stage.reborrow().map_unchanged(|stage| &mut stage.fraction).set_if_neq(fraction);
        }
        GateState::Waiting => {}
    }
    let running_since = stage.resumed_at_secs.unwrap_or(now);
    let timeout = policy::stall_timeout(&stage.policy, stage.stalls);
    if policy::is_stalled(gate.last_change_secs, running_since, now, timeout) {
        stage.stalls = stage.stalls.saturating_add(1);
        return Outcome::Failed(StageFailure::Stalled { secs: timeout });
    }
    Outcome::Continue
}

/// Pipeline warm-up: done when the gate confirms, or (with a warning) when it times out.
/// Pipeline errors are logged but never block the player.
fn follow_pipelines(
    stage: &mut Mut<LoadingStageState>,
    gate: &mut Mut<PipelineGate>,
    status: Option<&RenderPipelineStatus>,
    now: f32,
) -> Outcome {
    let Some(status) = status else {
        return Outcome::Continue;
    };
    // Rough (new pipelines can still be queued), so never let it move backwards.
    let fraction = PipelineGate::fraction(status).max(stage.fraction);
    stage.reborrow().map_unchanged(|stage| &mut stage.fraction).set_if_neq(fraction);
    let waited = now - gate.started_at_secs;
    match gate.observe(status, now) {
        GateResult::Waiting => Outcome::Continue,
        GateResult::Ready => {
            info!("pipelines: ready {}, failed {}, waited {waited:.2} s", status.ready, status.failed);
            if status.failed > 0 {
                warn!("{} render pipelines failed to compile", status.failed);
            }
            Outcome::Completed { items: 0 }
        }
        GateResult::TimedOut => {
            warn!(
                "pipeline warm-up timed out after {waited:.2} s: ready {}, waiting {}, failed {}",
                status.ready, status.waiting, status.failed
            );
            Outcome::Completed { items: 0 }
        }
    }
}
