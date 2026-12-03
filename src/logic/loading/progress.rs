//! `LoadingProgress`: the one summary every loading UI reads (overall percent,
//! headline, part counts, current file, blocked stage, fade). Rebuilt every frame
//! from the stage entities and written only when it changes.

use bevy::prelude::*;

use crate::events::messages::loading::StageFailure;
use crate::sdk::assets::plan::{LoadingPlanError, LoadingScreenId, LoadingSubject, ScreenExit};
use crate::sdk::assets::stages::StageStartError;
use crate::sdk::assets::tracking::{ItemStatus, TrackedAssets, TrackedSummary, file_name};

use super::policy::{ascii_only, weighted_overall};
use super::run::{ActiveLoading, LoadingPhase};
use super::stages::{LoadingStageState, StageStatus};

/// What every loading UI shows. Rebuilt each frame, written only when it changes.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LoadingProgress {
    pub screen: LoadingScreenId,
    /// Weighted 0.0..=1.0 over enabled stages.
    pub overall: f32,
    /// Headline of the first running (or blocked) stage in plan order.
    pub headline: String,
    /// Counts of the stage marked `show_item_counts` (the parts).
    pub item_counts: Option<ItemCounts>,
    /// File name of the last asset that finished, e.g. "Right_04_Forearm.gltf".
    pub current_item: Option<String>,
    pub phase: LoadingPhase,
    /// 0.0 (visible) ..= 1.0 (fully faded to the veil). Always 0.0 on a hand-off screen.
    pub fade_out: f32,
    pub blocked: Option<BlockedStage>,
}

/// Done / total assets of one stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemCounts {
    pub done: u32,
    pub total: u32,
}

/// The stage the error panel is about.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockedStage {
    pub stage: Entity,
    pub label: String,
    pub failure: StageFailure,
    /// First failing path and error, ASCII-sanitized for the default font.
    pub first_error: Option<String>,
    pub can_skip: bool,
}

impl LoadingProgress {
    /// Nothing loaded yet.
    pub fn new(screen: LoadingScreenId, phase: LoadingPhase) -> Self {
        Self {
            screen,
            overall: 0.0,
            headline: String::new(),
            item_counts: None,
            current_item: None,
            phase,
            fade_out: 0.0,
            blocked: None,
        }
    }
}

/// Rebuilds [`LoadingProgress`] from the stages; writes it only when it changed. `{region}` in a headline
/// becomes the [`LoadingSubject`] (the region being entered).
#[allow(clippy::type_complexity, reason = "one query per stage view")]
pub(super) fn update_loading_progress(
    time: Res<Time<Real>>,
    active: Res<ActiveLoading>,
    plan_error: Option<Res<LoadingPlanError>>,
    subject: Option<Res<LoadingSubject>>,
    stages: Query<(
        Entity,
        &LoadingStageState,
        Option<&TrackedSummary>,
        Option<&TrackedAssets>,
        Option<&StageStartError>,
    )>,
    mut progress: ResMut<LoadingProgress>,
) {
    let mut sorted: Vec<_> = stages.iter().collect();
    sorted.sort_by_key(|(_, stage, ..)| stage.order);

    let overall = weighted_overall(sorted.iter().map(|(_, stage, ..)| {
        let fraction = if stage.status.is_resolved() { 1.0 } else { stage.fraction };
        (stage.weight, fraction)
    }));

    let is_active = |status: StageStatus| {
        matches!(
            status,
            StageStatus::Running | StageStatus::RetryWaiting { .. } | StageStatus::Blocked(_)
        )
    };
    let headline = sorted
        .iter()
        .find(|(_, stage, ..)| is_active(stage.status))
        .or_else(|| sorted.iter().find(|(_, stage, ..)| !stage.status.is_resolved()))
        .or_else(|| sorted.last())
        .map(|(_, stage, ..)| LoadingSubject::fill(subject.as_deref(), &stage.headline))
        .unwrap_or_default();

    let item_counts = sorted
        .iter()
        .find(|(_, stage, ..)| stage.show_item_counts)
        .and_then(|(_, _, _, tracked, _)| tracked.as_deref())
        .map(|tracked| ItemCounts {
            done: count_u32(tracked.0.iter().filter(|item| item.status == ItemStatus::Loaded).count()),
            total: count_u32(tracked.0.len()),
        });

    let current_item = sorted
        .iter()
        .filter_map(|(_, _, summary, ..)| summary.as_deref())
        .filter_map(|summary| summary.last_loaded.as_deref().map(|name| (summary.last_change_secs, name)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| ascii_only(&file_name(name)));

    let blocked = sorted.iter().find_map(|(entity, stage, _, tracked, start_error)| {
        let StageStatus::Blocked(failure) = stage.status else {
            return None;
        };
        let first_error = match failure {
            StageFailure::InvalidPlan => plan_error.as_deref().map(|error| error.0.to_string()),
            StageFailure::MissingInput => start_error.map(|error| error.0.clone()),
            StageFailure::AssetsFailed { .. } | StageFailure::Stalled { .. } => first_failed_item(*tracked),
        };
        Some(BlockedStage {
            stage: *entity,
            label: stage.label.clone(),
            failure,
            first_error: first_error.map(|text| ascii_only(&text)),
            can_skip: stage.policy.skippable && failure != StageFailure::InvalidPlan,
        })
    });

    let now = time.elapsed_secs();
    // A hand-off screen never fades to the veil: its shared elements carry over.
    let fade_out = match (active.exit, active.phase) {
        (ScreenExit::AwaitContinue, _) => 0.0,
        (ScreenExit::Fade, LoadingPhase::FadingOut { started_at_secs }) if active.fade_out_secs > 0.0 => {
            ((now - started_at_secs) / active.fade_out_secs).clamp(0.0, 1.0)
        }
        (ScreenExit::Fade, LoadingPhase::FadingOut { .. } | LoadingPhase::Leaving) => 1.0,
        (
            ScreenExit::Fade,
            LoadingPhase::Loading | LoadingPhase::Holding | LoadingPhase::AwaitingContinue { .. } | LoadingPhase::Fatal,
        ) => 0.0,
    };

    progress.set_if_neq(LoadingProgress {
        screen: active.screen,
        overall,
        headline,
        item_counts,
        current_item,
        phase: active.phase,
        fade_out,
        blocked,
    });
}

/// "file.gltf: error text" of the first failed item.
fn first_failed_item(tracked: Option<&TrackedAssets>) -> Option<String> {
    tracked?.0.iter().find_map(|item| match &item.status {
        ItemStatus::Failed(error) => Some(format!("{}: {error}", file_name(&item.path))),
        ItemStatus::Loading | ItemStatus::Loaded => None,
    })
}

fn count_u32(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
