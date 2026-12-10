//! Headless tests of the loading rules without asset IO: stage order through `after`, progress
//! (monotonic, inside 0..=1), retry / skip refusals and acceptance on a blocked stage, the fatal
//! path of a missing plan, and the `{region}` headline. A `Collections([RegionCatalog])` stage
//! blocks deterministically (no catalog -> it cannot start) and completes once a catalog and a
//! target exist, so no file has to load.

use std::time::Duration;

use bevy::app::TaskPoolPlugin;
use bevy::asset::AssetPlugin;
use bevy::ecs::message::MessageCursor;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use proptest::prelude::*;

use super::policy::weighted_overall;
use super::{ActiveLoading, LoadingPhase, LoadingPlugin, LoadingProgress, LoadingStageState, StageStatus};
use crate::events::EventsPlugin;
use crate::events::messages::loading::{
    LeaveLoadingRequested, LoadingRetryRequested, LoadingSkipRequested, LoadingStageFailed, LoadingStageRetrying,
    LoadingStageSkipped, LoadingStageStarted, StageFailure,
};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::assets::plan::{
    CollectionKey, FailurePolicy, LoadingPlan, LoadingScreenId, LoadingSubject, ScreenExit, ScreenPlan, StageKind,
    StagePlan,
};
use crate::sdk::schedule::{AppState, SchedulePlugin};
use crate::sdk::settings::AccessibilitySettings;
use crate::sdk::world::{RegionCatalog, RegionLoadTarget};
use bevy::prelude::*;

const FRAME: Duration = Duration::from_millis(100);

fn policy(skippable: bool) -> FailurePolicy {
    FailurePolicy { auto_retries: 0, retry_delay_secs: 0.0, stall_timeout_secs: 30.0, skippable }
}

fn stage(id: &str, kind: StageKind, after: &[&str], skippable: bool) -> StagePlan {
    StagePlan {
        id: id.to_owned(),
        label: id.to_owned(),
        headline: format!("Loading {id}"),
        kind,
        weight: 1.0,
        after: after.iter().map(|id| (*id).to_owned()).collect(),
        enabled: true,
        show_in_checklist: true,
        show_item_counts: false,
        failure: policy(skippable),
    }
}

fn catalog_stage(id: &str, skippable: bool) -> StagePlan {
    stage(id, StageKind::Collections(vec![CollectionKey::RegionCatalog]), &[], skippable)
}

/// A plan with one Boot screen holding `stages`.
fn plan(stages: Vec<StagePlan>) -> LoadingPlan {
    let mut plan = LoadingPlan::embedded().expect("embedded plan is valid");
    plan.screens = vec![ScreenPlan {
        screen: LoadingScreenId::Boot,
        min_display_secs: 0.0,
        fade_in_secs: 0.0,
        fade_out_secs: 0.0,
        exit: ScreenExit::Fade,
        stages,
    }];
    plan
}

fn loading_app(plan: Option<LoadingPlan>) -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin))
        .add_plugins((crate::sdk::assets::loaders::plugin, crate::sdk::assets::tracking::plugin))
        .init_resource::<AccessibilitySettings>();
    if let Some(plan) = plan {
        app.insert_resource(plan);
    }
    app.add_plugins(LoadingPlugin);
    app
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().write_message(message);
}

fn stage_state(app: &mut App, id: &str) -> (Entity, LoadingStageState) {
    let mut stages = app.world_mut().query::<(Entity, &LoadingStageState)>();
    stages
        .iter(app.world())
        .find(|(_, stage)| stage.id == id)
        .map(|(entity, stage)| (entity, stage.clone()))
        .expect("stage entity")
}

/// Steps until a stage blocks; returns its failure message.
fn run_until_blocked(app: &mut App, failed: &mut MessageCursor<LoadingStageFailed>) -> LoadingStageFailed {
    for _ in 0..20 {
        app.update();
        if let Some(failure) = drain(app, failed).pop() {
            return failure;
        }
    }
    panic!("no stage blocked within 20 frames");
}

#[test]
fn stages_start_in_after_order_and_disabled_dependencies_count_as_done() {
    let mut disabled = stage("disabled", StageKind::Stub, &[], false);
    disabled.enabled = false;
    let mut app = loading_app(Some(plan(vec![
        stage("c", StageKind::Stub, &["b"], false),
        stage("b", StageKind::Stub, &["a", "disabled"], false),
        stage("a", StageKind::Stub, &[], false),
        disabled,
    ])));
    let mut started = MessageCursor::<LoadingStageStarted>::default();
    let mut order = Vec::new();
    for _ in 0..10 {
        app.update();
        order.extend(drain(&app, &mut started).into_iter().map(|started| started.id));
    }
    assert_eq!(order, ["a", "b", "c"], "a stage starts only after its `after` stages resolved");
}

#[test]
fn progress_is_monotonic_and_inside_zero_to_one() {
    let mut app = loading_app(Some(plan(vec![
        stage("a", StageKind::Stub, &[], false),
        stage("b", StageKind::Stub, &["a"], false),
        stage("c", StageKind::Stub, &["b"], false),
    ])));
    let mut leave = MessageCursor::<LeaveLoadingRequested>::default();
    let mut last = 0.0_f32;
    let mut left = false;
    for _ in 0..20 {
        app.update();
        if let Some(progress) = app.world().get_resource::<LoadingProgress>() {
            assert!((0.0..=1.0).contains(&progress.overall), "overall {}", progress.overall);
            assert!(progress.overall >= last, "progress went back from {last} to {}", progress.overall);
            last = progress.overall;
        }
        left |= !drain(&app, &mut leave).is_empty();
    }
    assert!((last - 1.0).abs() < 1e-6, "ends full");
    assert!(left, "the screen asks to leave once everything resolved");
}

#[test]
fn blocked_stage_shows_in_progress_and_skip_needs_a_skippable_stage() {
    let mut app = loading_app(Some(plan(vec![catalog_stage("catalog", false)])));
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let mut skipped = MessageCursor::<LoadingStageSkipped>::default();
    let failure = run_until_blocked(&mut app, &mut failed);
    assert_eq!(failure.failure, StageFailure::MissingInput);
    assert!(!failure.can_skip);
    let blocked = app.world().resource::<LoadingProgress>().blocked.clone().expect("blocked stage in progress");
    assert_eq!(blocked.stage, failure.stage);
    assert_eq!(blocked.first_error.as_deref(), Some("region catalog is missing"));
    assert!(!blocked.can_skip);

    send(&mut app, LoadingSkipRequested { stage: failure.stage });
    app.update();
    assert!(drain(&app, &mut skipped).is_empty(), "a non-skippable stage is never skipped");
    assert!(matches!(stage_state(&mut app, "catalog").1.status, StageStatus::Blocked(_)));
}

#[test]
fn skip_on_a_skippable_blocked_stage_finishes_the_screen() {
    let mut app = loading_app(Some(plan(vec![catalog_stage("catalog", true)])));
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let mut skipped = MessageCursor::<LoadingStageSkipped>::default();
    let mut leave = MessageCursor::<LeaveLoadingRequested>::default();
    let failure = run_until_blocked(&mut app, &mut failed);
    send(&mut app, LoadingSkipRequested { stage: failure.stage });
    let (mut left, mut skips) = (false, 0);
    for _ in 0..5 {
        app.update();
        left |= !drain(&app, &mut leave).is_empty();
        skips += drain(&app, &mut skipped).len();
    }
    assert_eq!(skips, 1);
    assert_eq!(stage_state(&mut app, "catalog").1.status, StageStatus::Skipped);
    assert!(left);
}

#[test]
fn retry_restarts_a_blocked_stage_and_completes_once_the_input_exists() {
    let mut app = loading_app(Some(plan(vec![catalog_stage("catalog", false)])));
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let mut retrying = MessageCursor::<LoadingStageRetrying>::default();
    let failure = run_until_blocked(&mut app, &mut failed);

    // Still missing: the retry is accepted, the stage blocks again.
    send(&mut app, LoadingRetryRequested { stage: failure.stage });
    let again = run_until_blocked(&mut app, &mut failed);
    assert_eq!(again.failure, StageFailure::MissingInput);
    assert_eq!(drain(&app, &mut retrying).len(), 1);

    // With a catalog and a target, the retry completes the stage.
    let catalog = RegionCatalog::embedded().expect("embedded catalog");
    let region = catalog.start_region.clone();
    app.insert_resource(catalog).insert_resource(RegionLoadTarget { region });
    send(&mut app, LoadingRetryRequested { stage: failure.stage });
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(stage_state(&mut app, "catalog").1.status, StageStatus::Completed);
    assert_eq!(stage_state(&mut app, "catalog").1.attempts, 0, "a manual retry resets the automatic attempts");
}

#[test]
fn retry_and_skip_of_a_stage_that_is_not_blocked_are_ignored() {
    let mut app = loading_app(Some(plan(vec![stage("a", StageKind::Stub, &[], true)])));
    let mut retrying = MessageCursor::<LoadingStageRetrying>::default();
    let mut skipped = MessageCursor::<LoadingStageSkipped>::default();
    app.update();
    let (entity, _) = stage_state(&mut app, "a");
    send(&mut app, LoadingRetryRequested { stage: entity });
    send(&mut app, LoadingSkipRequested { stage: entity });
    // An entity that is not a stage at all.
    let stranger = app.world_mut().spawn_empty().id();
    send(&mut app, LoadingRetryRequested { stage: stranger });
    app.update();
    assert!(drain(&app, &mut retrying).is_empty());
    assert!(drain(&app, &mut skipped).is_empty());
}

#[test]
fn a_missing_plan_is_fatal_and_ignores_retry_and_skip() {
    let mut app = loading_app(None);
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let mut retrying = MessageCursor::<LoadingStageRetrying>::default();
    let failure = run_until_blocked(&mut app, &mut failed);
    assert_eq!(failure.failure, StageFailure::InvalidPlan);
    assert_eq!(app.world().resource::<ActiveLoading>().phase, LoadingPhase::Fatal);
    send(&mut app, LoadingRetryRequested { stage: failure.stage });
    send(&mut app, LoadingSkipRequested { stage: failure.stage });
    app.update();
    app.update();
    assert!(drain(&app, &mut retrying).is_empty());
    assert_eq!(app.world().resource::<ActiveLoading>().phase, LoadingPhase::Fatal, "only Quit is possible");
    assert!(app.world().resource::<LoadingProgress>().blocked.as_ref().is_some_and(|blocked| !blocked.can_skip));
}

#[test]
fn region_headline_names_the_subject() {
    let mut first = stage("catalog", StageKind::Collections(vec![CollectionKey::RegionCatalog]), &[], false);
    first.headline = "Entering {region}".to_owned();
    let mut app = loading_app(Some(plan(vec![first])));
    app.insert_resource(LoadingSubject("Verdant Valley".to_owned()));
    app.update();
    app.update();
    assert_eq!(app.world().resource::<LoadingProgress>().headline, "Entering Verdant Valley");
}

#[test]
fn leaving_the_loading_state_removes_the_screen() {
    let mut app = loading_app(Some(plan(vec![catalog_stage("catalog", false)])));
    app.update();
    assert!(app.world().contains_resource::<ActiveLoading>());
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.update();
    assert!(!app.world().contains_resource::<ActiveLoading>());
    let mut stages = app.world_mut().query::<&LoadingStageState>();
    assert_eq!(stages.iter(app.world()).count(), 0, "stage entities are scoped to the loading state");
}

proptest! {
    #[test]
    fn weighted_progress_is_bounded_and_grows_with_any_fraction(
        parts in prop::collection::vec((0.0f32..10.0, 0.0f32..=1.0), 1..12),
        index in 0usize..12,
        bump in 0.0f32..=1.0,
    ) {
        let overall = weighted_overall(parts.iter().copied());
        prop_assert!((0.0..=1.0).contains(&overall));
        let mut more = parts.clone();
        if let Some(part) = more.get_mut(index % parts.len()) {
            part.1 = (part.1 + bump).min(1.0);
        }
        prop_assert!(weighted_overall(more) + 1e-5 >= overall, "finishing more never lowers the bar");
    }
}

/// A `TerrainBuild` stage (`sdk::terrain::prebuild`) with a fake ground root: it asks for the ground, follows the
/// build's progress (each new mesh resets the stall timer), blocks once the build stops moving, rebuilds on a
/// retry and completes on `TerrainReady`.
#[test]
fn terrain_build_stage_follows_the_prebuilt_ground() {
    use crate::sdk::terrain::TerrainBuildProgress;
    use crate::sdk::terrain::desc::TerrainReady;
    use crate::sdk::terrain::prebuild::{GroundPrebuildRequested, PrebuiltGround};

    let mut terrain = stage("terrain", StageKind::TerrainBuild, &[], false);
    terrain.failure.stall_timeout_secs = 1.0;
    let mut app = loading_app(Some(plan(vec![terrain])));
    let region = with_loaded_region(&mut app);
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let mut leave = MessageCursor::<LeaveLoadingRequested>::default();
    app.update();
    app.update();
    assert!(app.world().contains_resource::<GroundPrebuildRequested>(), "the stage asks the scene for the ground");
    // The scene's answer: a prebuilt root.
    app.world_mut().remove_resource::<GroundPrebuildRequested>();
    let progress = TerrainBuildProgress { meshes_total: 40, meshes_ready: 0, collider_ready: false };
    // A stale root of another region never counts.
    app.world_mut().spawn((PrebuiltGround { region: "elsewhere".to_owned() }, TerrainReady));
    let root = app.world_mut().spawn((PrebuiltGround { region }, progress)).id();
    // 3 s of steady progress (one mesh every 0.2 s): longer than the stall timeout, but never stalled.
    for frame in 0..30_u32 {
        if frame % 2 == 0 {
            let mut progress = app.world_mut().get_mut::<TerrainBuildProgress>(root).expect("root");
            progress.meshes_ready += 1;
        }
        app.update();
        assert!(drain(&app, &mut failed).is_empty(), "a moving build never stalls (frame {frame})");
    }
    let (entity, running) = stage_state(&mut app, "terrain");
    assert_eq!(running.status, StageStatus::Running);
    assert!(running.fraction > 0.3 && running.fraction < 0.9, "progress follows the meshes: {}", running.fraction);
    // The build stops moving: blocked as stalled (no automatic retries in this policy).
    let failure = run_until_blocked(&mut app, &mut failed);
    assert!(matches!(failure.failure, StageFailure::Stalled { .. }), "{failure:?}");
    // Retry: the ground is asked for again.
    send(&mut app, LoadingRetryRequested { stage: entity });
    app.update();
    assert!(app.world().contains_resource::<GroundPrebuildRequested>(), "a retry rebuilds the ground");
    assert_eq!(stage_state(&mut app, "terrain").1.status, StageStatus::Running);
    // Ready: the stage completes and the screen leaves.
    app.world_mut().entity_mut(root).insert(TerrainReady);
    let mut left = false;
    for _ in 0..10 {
        app.update();
        left |= !drain(&app, &mut leave).is_empty();
    }
    assert_eq!(stage_state(&mut app, "terrain").1.status, StageStatus::Completed);
    assert!(left, "the screen leaves once the ground is ready");
}

/// The catalog's start region as the load target, with its manifest loaded (what the manifest stage leaves).
fn with_loaded_region(app: &mut App) -> String {
    use crate::sdk::assets::handles::region::LoadedRegion;
    use crate::sdk::world::RegionManifest;

    let catalog = RegionCatalog::embedded().expect("embedded catalog");
    let region = catalog.start_region.clone();
    let mut manifest = crate::logic::world::test_support::test_region();
    manifest.id = region.clone();
    let handle = app.world_mut().resource_mut::<Assets<RegionManifest>>().add(manifest);
    app.insert_resource(catalog)
        .insert_resource(RegionLoadTarget { region: region.clone() })
        .insert_resource(LoadedRegion { region: region.clone(), manifest: handle });
    region.to_string()
}

/// Review R3-1: with no loaded region (an invalid catalog, or the manifest stage skipped) a `TerrainBuild` stage
/// has nothing to build and completes at once, so the screen reaches the fallback level instead of stalling.
#[test]
fn terrain_build_stage_without_a_region_completes_at_once() {
    use crate::sdk::terrain::prebuild::GroundPrebuildRequested;

    let mut skipped_manifest = catalog_stage("manifest", true);
    skipped_manifest.enabled = true;
    let terrain = stage("terrain", StageKind::TerrainBuild, &["manifest"], false);
    let mut app = loading_app(Some(plan(vec![skipped_manifest, terrain])));
    let mut failed = MessageCursor::<LoadingStageFailed>::default();
    let blocked = run_until_blocked(&mut app, &mut failed);
    send(&mut app, LoadingSkipRequested { stage: blocked.stage });
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(stage_state(&mut app, "terrain").1.status, StageStatus::Completed);
    assert!(!app.world().contains_resource::<GroundPrebuildRequested>(), "nothing asked of the scene");
}
