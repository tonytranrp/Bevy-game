//! Retry / skip orders from the error panel (the only handler), and automatic
//! retries once their delay has passed.

use bevy::prelude::*;

use crate::events::messages::loading::{
    LoadingRetryRequested, LoadingSkipRequested, LoadingStageRetrying, LoadingStageSkipped,
};
use crate::sdk::assets::stages::{StageStartError, apply_skip_fallback, retry_failed_items, start_stage};

use super::run::{ActiveLoading, LoadingPhase};
use super::stages::{LoadingStageState, StageStatus};

/// The single handler for `LoadingRetryRequested` and `LoadingSkipRequested`.
/// Retry: only blocked stages; resets the automatic attempts. Skip: only blocked,
/// skippable stages; installs the stage's fallback. Nothing works in the `Fatal` phase.
#[allow(clippy::too_many_arguments, reason = "one reader/writer per loading order and fact")]
pub(super) fn handle_loading_requests(
    mut commands: Commands,
    time: Res<Time<Real>>,
    active: Res<ActiveLoading>,
    mut retry: MessageReader<LoadingRetryRequested>,
    mut skip: MessageReader<LoadingSkipRequested>,
    mut stages: Query<(&mut LoadingStageState, Has<StageStartError>)>,
    mut retrying: MessageWriter<LoadingStageRetrying>,
    mut skipped: MessageWriter<LoadingStageSkipped>,
) {
    let fatal = active.phase == LoadingPhase::Fatal;
    let now = time.elapsed_secs();

    for request in retry.read() {
        if fatal {
            warn!("retry ignored: the loading plan is invalid");
            continue;
        }
        let Ok((mut stage, cannot_start)) = stages.get_mut(request.stage) else {
            warn!("retry ignored: {} is not a loading stage", request.stage);
            continue;
        };
        if !matches!(stage.status, StageStatus::Blocked(_)) {
            continue;
        }
        if cannot_start {
            // Start again from scratch: the missing input may exist now.
            commands.entity(request.stage).remove::<StageStartError>();
            commands.queue(start_stage(request.stage, stage.kind.clone(), now));
        } else {
            commands.queue(retry_failed_items(request.stage));
        }
        stage.attempts = 0;
        stage.resume(now);
        info!("loading stage {}: retry requested", stage.id);
        retrying.write(LoadingStageRetrying {
            screen: active.screen,
            stage: request.stage,
            id: stage.id.clone(),
            attempt: 1,
            delay_secs: 0.0,
        });
    }

    for request in skip.read() {
        if fatal {
            warn!("skip ignored: the loading plan is invalid");
            continue;
        }
        let Ok((mut stage, _)) = stages.get_mut(request.stage) else {
            warn!("skip ignored: {} is not a loading stage", request.stage);
            continue;
        };
        if !matches!(stage.status, StageStatus::Blocked(_)) {
            continue;
        }
        if !stage.policy.skippable {
            warn!("loading stage {} cannot be skipped", stage.id);
            continue;
        }
        commands.queue(apply_skip_fallback(stage.kind.clone()));
        stage.status = StageStatus::Skipped;
        warn!("loading stage {} skipped by the player", stage.id);
        skipped.write(LoadingStageSkipped {
            screen: active.screen,
            stage: request.stage,
            id: stage.id.clone(),
        });
    }
}

/// `RetryWaiting` stages whose delay passed: reload the failed items, back to `Running`.
pub(super) fn resume_retries(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut stages: Query<(Entity, &mut LoadingStageState)>,
) {
    let now = time.elapsed_secs();
    for (entity, mut stage) in &mut stages {
        let StageStatus::RetryWaiting { resume_at_secs } = stage.status else {
            continue;
        };
        if now < resume_at_secs {
            continue;
        }
        commands.queue(retry_failed_items(entity));
        stage.resume(now);
    }
}
