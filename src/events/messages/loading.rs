//! Loading screens (boot and "entering the world"): stage lifecycle facts and the
//! orders sent by the error panel.
//!
//! Values that change every frame (overall percent, item counts, current file) are
//! not messages: read `logic::loading::LoadingProgress` and the
//! `logic::loading::LoadingStageState` components instead.

use bevy::prelude::*;

use crate::sdk::assets::plan::LoadingScreenId;

/// Why a stage stopped. Asset paths and error text arrive in [`LoadingAssetFailed`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StageFailure {
    /// One or more of the stage's assets failed to load.
    AssetsFailed { failed: u32 },
    /// Nothing finished or failed for `secs` seconds (the stage's stall timeout).
    Stalled { secs: f32 },
    /// The stage could not start because an input it needs is missing
    /// (for example the parts stage without loaded manifests).
    MissingInput,
    /// `assets/config/loading_plan.ron` is invalid; nothing can be loaded.
    InvalidPlan,
}

/// Fact: a loading screen began.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct LoadingStarted {
    pub screen: LoadingScreenId,
    /// Number of enabled stages on this screen.
    pub stages: u32,
}

/// Fact: a stage started loading (its dependencies are completed or skipped).
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingStageStarted {
    pub screen: LoadingScreenId,
    /// The stage entity (lives until the loading state is left).
    pub stage: Entity,
    /// Stable id from the loading plan, e.g. `"armour_parts"`.
    pub id: String,
}

/// Fact: one asset of a stage failed to load. Sent once per failure and attempt.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingAssetFailed {
    pub screen: LoadingScreenId,
    pub stage: Entity,
    pub id: String,
    /// Asset path, e.g. `"Arms/Left/01_Shoulder/Left_01_Shoulder.gltf#Scene0"`.
    pub path: String,
    /// The asset server's error text.
    pub error: String,
    /// 1 for the first try, 2 for the first retry, ...
    pub attempt: u32,
}

/// Fact: a stage will retry its failed assets after `delay_secs`.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingStageRetrying {
    pub screen: LoadingScreenId,
    pub stage: Entity,
    pub id: String,
    pub attempt: u32,
    pub delay_secs: f32,
}

/// Fact: a stage stopped and needs the player: Retry, Skip (if `can_skip`) or Quit.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingStageFailed {
    pub screen: LoadingScreenId,
    pub stage: Entity,
    pub id: String,
    pub failure: StageFailure,
    pub attempts: u32,
    pub can_skip: bool,
}

/// Fact: a stage was skipped; its fallback (if it has one) is in place.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingStageSkipped {
    pub screen: LoadingScreenId,
    pub stage: Entity,
    pub id: String,
}

/// Fact: every asset of a stage is loaded and its resources are inserted.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingStageCompleted {
    pub screen: LoadingScreenId,
    pub stage: Entity,
    pub id: String,
    /// Number of tracked assets (0 for stages without assets).
    pub items: u32,
    /// Real seconds from the stage start to completion.
    pub secs: f32,
}

/// Fact: every stage is completed or skipped. The screen now holds for its
/// minimum display time, fades out, then asks to leave.
#[derive(Message, Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct LoadingFinished {
    pub screen: LoadingScreenId,
    /// Real seconds since the screen started.
    pub secs: f32,
    /// Number of skipped stages.
    pub skipped: u32,
}

/// Order: retry the failed assets of a blocked stage. Handled by `logic::loading`.
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadingRetryRequested {
    pub stage: Entity,
}

/// Order: skip a blocked stage. Ignored when the stage is not skippable.
/// Handled by `logic::loading`.
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadingSkipRequested {
    pub stage: Entity,
}

/// Order: leave the loading screen for its next state.
/// Handled by `logic::state::app_state::handle_flow_requests`.
#[derive(Message, Debug, Clone, Copy)]
pub struct LeaveLoadingRequested {
    pub screen: LoadingScreenId,
}
