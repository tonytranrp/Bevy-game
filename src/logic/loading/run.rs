//! Screen lifecycle: begin (spawn the stage entities), end (remove the screen
//! resources) and the screen phases Loading -> Holding -> FadingOut -> Leaving, or, for a
//! hand-off screen (`exit: AwaitContinue`), Loading -> Holding -> AwaitingContinue -> Leaving.
//! Boot and "entering the world" use the same code, driven by the loading plan.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::frontend::{ContinueRequested, TitleMomentStarted};
use crate::events::messages::loading::{
    LeaveLoadingRequested, LoadingFinished, LoadingStageFailed, LoadingStarted, StageFailure,
};
use crate::sdk::assets::frontend::FrontEndTuning;
use crate::sdk::assets::plan::{FailurePolicy, LoadingPlan, LoadingScreenId, ScreenExit, StageKind};
use crate::sdk::render::warmup::RenderPipelineStatus;
use crate::sdk::settings::AccessibilitySettings;

use super::progress::LoadingProgress;
use super::stages::{LoadingStageState, StageStatus};

/// Id of the placeholder stage that carries the "invalid plan" error.
const INVALID_PLAN_STAGE_ID: &str = "loading_plan";
/// Label and headline of that placeholder (default font: ASCII only).
const INVALID_PLAN_TEXT: &str = "The loading plan is invalid";

/// The loading screen currently running. Only present in `Boot` / `LoadingGame`.
#[derive(Resource, Debug, Clone)]
pub struct ActiveLoading {
    pub screen: LoadingScreenId,
    /// Real time the screen started.
    pub started_at_secs: f32,
    pub min_display_secs: f32,
    pub fade_out_secs: f32,
    /// How the screen is left (from the plan; `Fade` for the invalid-plan screen).
    pub exit: ScreenExit,
    pub phase: LoadingPhase,
}

/// Where the loading screen is, after its stages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadingPhase {
    Loading,
    /// Everything resolved; waiting for the minimum display time.
    Holding,
    FadingOut { started_at_secs: f32 },
    /// Title moment of a hand-off screen: everything is loaded, "PRESS ANY KEY" shows and the
    /// screen waits for a `ContinueRequested`. A request that arrives before the title moment's
    /// input delay (its clip length) is kept in `requested` and acted on when the delay ends.
    AwaitingContinue { since_secs: f32, requested: bool },
    /// `LeaveLoadingRequested` was sent.
    Leaving,
    /// The plan is invalid; only Quit is possible.
    Fatal,
}

pub(super) fn plugin(app: &mut App) {
    for screen in LoadingScreenId::ALL {
        app.add_systems(OnEnter(screen.loading_state()), begin_loading(screen))
            .add_systems(OnExit(screen.loading_state()), end_loading);
    }
}

/// `OnEnter(screen.loading_state())`: one entity per enabled stage, the screen
/// resources, and `LoadingStarted`. An invalid or missing plan gives the `Fatal`
/// phase and a blocked placeholder stage (Quit only).
#[allow(clippy::type_complexity, reason = "the system's parameter list, spelled out for the OnEnter closure")]
fn begin_loading(
    screen: LoadingScreenId,
) -> impl FnMut(Commands, Option<Res<LoadingPlan>>, Res<Time<Real>>, MessageWriter<LoadingStarted>, MessageWriter<LoadingStageFailed>)
{
    move |mut commands, plan, time, mut started, mut failed| {
        let now = time.elapsed_secs();
        let Some(screen_plan) = plan.as_deref().and_then(|plan| plan.screen(screen)) else {
            begin_fatal(&mut commands, screen, now, &mut failed);
            return;
        };
        let mut count: u32 = 0;
        for (order, stage) in screen_plan.stages.iter().enumerate().filter(|(_, stage)| stage.enabled) {
            let order = u16::try_from(order).unwrap_or(u16::MAX);
            commands.spawn((
                Name::new(format!("Loading stage {}", stage.id)),
                LoadingStageState::from_plan(screen, order, stage),
                DespawnOnExit(screen.loading_state()),
            ));
            count = count.saturating_add(1);
        }
        commands.insert_resource(ActiveLoading {
            screen,
            started_at_secs: now,
            min_display_secs: screen_plan.min_display_secs,
            fade_out_secs: screen_plan.fade_out_secs,
            exit: screen_plan.exit,
            phase: LoadingPhase::Loading,
        });
        commands.insert_resource(LoadingProgress::new(screen, LoadingPhase::Loading));
        started.write(LoadingStarted { screen, stages: count });
    }
}

/// The fatal path: nothing can load, the error panel offers Quit only.
fn begin_fatal(
    commands: &mut Commands,
    screen: LoadingScreenId,
    now: f32,
    failed: &mut MessageWriter<LoadingStageFailed>,
) {
    error!("no valid loading plan for {screen:?}: only Quit is possible");
    let failure = StageFailure::InvalidPlan;
    let stage = commands
        .spawn((
            Name::new("Loading stage (invalid plan)"),
            LoadingStageState::invalid_plan(screen, failure),
            DespawnOnExit(screen.loading_state()),
        ))
        .id();
    commands.insert_resource(ActiveLoading {
        screen,
        started_at_secs: now,
        min_display_secs: 0.0,
        fade_out_secs: 0.0,
        exit: ScreenExit::Fade,
        phase: LoadingPhase::Fatal,
    });
    commands.insert_resource(LoadingProgress::new(screen, LoadingPhase::Fatal));
    failed.write(LoadingStageFailed {
        screen,
        stage,
        id: INVALID_PLAN_STAGE_ID.to_owned(),
        failure,
        attempts: 0,
        can_skip: false,
    });
}

impl LoadingStageState {
    /// The invalid-plan placeholder: not in the plan, already blocked, no work,
    /// no retries, not skippable, not in the checklist.
    fn invalid_plan(screen: LoadingScreenId, failure: StageFailure) -> Self {
        Self {
            screen,
            id: INVALID_PLAN_STAGE_ID.to_owned(),
            label: INVALID_PLAN_TEXT.to_owned(),
            headline: INVALID_PLAN_TEXT.to_owned(),
            order: 0,
            weight: 0.0,
            kind: StageKind::Stub,
            after: Vec::new(),
            policy: FailurePolicy {
                auto_retries: 0,
                retry_delay_secs: 0.0,
                stall_timeout_secs: 0.0,
                skippable: false,
            },
            show_in_checklist: false,
            show_item_counts: false,
            status: StageStatus::Blocked(failure),
            attempts: 0,
            fraction: 0.0,
            started_at_secs: None,
            resumed_at_secs: None,
        }
    }
}

/// `OnExit(screen.loading_state())`: the stage entities go with `DespawnOnExit`.
fn end_loading(mut commands: Commands) {
    commands.remove_resource::<ActiveLoading>();
    commands.remove_resource::<LoadingProgress>();
    commands.remove_resource::<RenderPipelineStatus>();
}

/// The messages [`advance_loading_phase`] sends, in one parameter.
#[derive(SystemParam)]
pub(super) struct PhaseWriters<'w> {
    pub finished: MessageWriter<'w, LoadingFinished>,
    pub leave: MessageWriter<'w, LeaveLoadingRequested>,
    pub title: MessageWriter<'w, TitleMomentStarted>,
}

/// Loading -> (all stages resolved: `LoadingFinished`) Holding -> (minimum display time) then,
/// by the screen's exit policy:
/// - `Fade`: FadingOut -> (fade time; 0 with reduced motion) Leaving;
/// - `AwaitContinue`: AwaitingContinue (`TitleMomentStarted`) -> (a `ContinueRequested`, acted on
///   once the title moment's input delay has passed) Leaving.
///
/// Leaving sends `LeaveLoadingRequested` exactly once. Zero-length phases pass in the same frame.
/// This system is the only handler of `ContinueRequested`: requests in any other phase are dropped.
pub(super) fn advance_loading_phase(
    time: Res<Time<Real>>,
    mut active: ResMut<ActiveLoading>,
    stages: Query<&LoadingStageState>,
    settings: Option<Res<AccessibilitySettings>>,
    tuning: Option<Res<FrontEndTuning>>,
    mut continues: MessageReader<ContinueRequested>,
    mut out: PhaseWriters,
) {
    let now = time.elapsed_secs();
    let reduced_motion = settings.is_some_and(|settings| settings.reduced_motion);
    let fade_secs = if reduced_motion { 0.0 } else { active.fade_out_secs };
    let input_delay = tuning.map_or(0.0, |tuning| tuning.input_delay_secs(reduced_motion));
    // Only a request made while the title moment shows counts (never one from before it).
    let pressed = continues.read().count() > 0 && matches!(active.phase, LoadingPhase::AwaitingContinue { .. });
    let mut phase = active.phase;
    loop {
        let next = match phase {
            LoadingPhase::Loading => {
                if !stages.iter().all(|stage| stage.status.is_resolved()) {
                    break;
                }
                let skipped = stages.iter().filter(|stage| stage.status == StageStatus::Skipped).count();
                let secs = now - active.started_at_secs;
                info!("loading screen {:?} finished in {secs:.2} s ({skipped} skipped)", active.screen);
                out.finished.write(LoadingFinished {
                    screen: active.screen,
                    secs,
                    skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
                });
                LoadingPhase::Holding
            }
            LoadingPhase::Holding => {
                if now - active.started_at_secs < active.min_display_secs {
                    break;
                }
                match active.exit {
                    ScreenExit::Fade => LoadingPhase::FadingOut { started_at_secs: now },
                    ScreenExit::AwaitContinue => {
                        info!("loading screen {:?}: title moment, waiting for any key", active.screen);
                        out.title.write(TitleMomentStarted { screen: active.screen });
                        LoadingPhase::AwaitingContinue { since_secs: now, requested: false }
                    }
                }
            }
            LoadingPhase::FadingOut { started_at_secs } => {
                if now - started_at_secs < fade_secs {
                    break;
                }
                out.leave.write(LeaveLoadingRequested { screen: active.screen });
                LoadingPhase::Leaving
            }
            LoadingPhase::AwaitingContinue { since_secs, requested } => {
                let requested = requested || pressed;
                if !requested || now - since_secs < input_delay {
                    phase = LoadingPhase::AwaitingContinue { since_secs, requested };
                    break;
                }
                out.leave.write(LeaveLoadingRequested { screen: active.screen });
                LoadingPhase::Leaving
            }
            LoadingPhase::Leaving | LoadingPhase::Fatal => break,
        };
        phase = next;
    }
    if active.phase != phase {
        active.phase = phase;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::app::TaskPoolPlugin;
    use bevy::asset::AssetPlugin;
    use bevy::ecs::message::MessageCursor;
    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::events::EventsPlugin;
    use crate::events::messages::loading::{
        LoadingAssetFailed, LoadingSkipRequested, LoadingStageCompleted, LoadingStageRetrying,
        LoadingStageSkipped, LoadingStageStarted,
    };
    use crate::logic::loading::LoadingPlugin;
    use crate::sdk::assets::handles::character::CharacterManifests;
    use crate::sdk::assets::loaders::parts_manifest::PartsManifest;
    use crate::sdk::assets::plan::{CollectionKey, ScreenPlan, StagePlan};
    use crate::sdk::assets::tracking::{TrackedAssets, TrackedSummary};
    use crate::sdk::schedule::SchedulePlugin;

    /// Real time per `app.update()` (after the first, zero-length one).
    const FRAME: Duration = Duration::from_millis(100);
    /// Upper bound for tests that wait on real asset IO.
    const MAX_IO_UPDATES: usize = 5_000;

    fn policy(auto_retries: u32, skippable: bool) -> FailurePolicy {
        FailurePolicy {
            auto_retries,
            retry_delay_secs: 0.2,
            // 30 s = 300 updates: a retried item that never reports again still blocks.
            stall_timeout_secs: 30.0,
            skippable,
        }
    }

    fn stage(id: &str, kind: StageKind, failure: FailurePolicy) -> StagePlan {
        StagePlan {
            id: id.to_owned(),
            label: id.to_owned(),
            headline: id.to_owned(),
            kind,
            weight: 1.0,
            after: Vec::new(),
            enabled: true,
            show_in_checklist: true,
            show_item_counts: false,
            failure,
        }
    }

    /// The embedded plan (for its presentation tuning) with one Boot screen.
    fn boot_plan(stages: Vec<StagePlan>, min_display_secs: f32, fade_out_secs: f32) -> LoadingPlan {
        let mut plan = LoadingPlan::embedded().expect("embedded plan is valid");
        plan.screens = vec![ScreenPlan {
            screen: LoadingScreenId::Boot,
            min_display_secs,
            fade_in_secs: 0.0,
            fade_out_secs,
            exit: ScreenExit::Fade,
            stages,
        }];
        plan
    }

    /// Minimal headless app: assets from `assets/`, manual real time, the loading runner.
    fn test_app(plan: LoadingPlan) -> App {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), StatesPlugin, TimePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .add_plugins((SchedulePlugin, EventsPlugin))
            .add_plugins((crate::sdk::assets::loaders::plugin, crate::sdk::assets::tracking::plugin))
            .init_resource::<AccessibilitySettings>()
            .insert_resource(plan)
            .add_plugins(LoadingPlugin);
        app
    }

    /// Messages of type `M` written since the cursor last read.
    fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
        cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
    }

    fn now(app: &App) -> f32 {
        app.world().resource::<Time<Real>>().elapsed_secs()
    }

    /// All-stub screen: returns (real time of the leave request, leave requests in total).
    fn leave_time(reduced_motion: bool) -> (f32, usize) {
        let plan = boot_plan(
            vec![
                stage("a", StageKind::Stub, policy(0, false)),
                stage("b", StageKind::Stub, policy(0, false)),
            ],
            1.0,
            0.5,
        );
        let mut app = test_app(plan);
        app.world_mut().resource_mut::<AccessibilitySettings>().reduced_motion = reduced_motion;
        let mut finished = MessageCursor::<LoadingFinished>::default();
        let mut leave = MessageCursor::<LeaveLoadingRequested>::default();
        let (mut finished_count, mut leave_count, mut leave_at) = (0, 0, None);
        for _ in 0..40 {
            app.update();
            finished_count += drain(&app, &mut finished).len();
            let sent = drain(&app, &mut leave);
            if !sent.is_empty() && leave_at.is_none() {
                leave_at = Some(now(&app));
            }
            if leave_at.is_none() {
                let phase = app.world().resource::<ActiveLoading>().phase;
                assert_ne!(phase, LoadingPhase::Leaving, "left without a leave request");
            }
            leave_count += sent.len();
        }
        assert_eq!(finished_count, 1, "LoadingFinished exactly once");
        (leave_at.expect("a leave request was sent"), leave_count)
    }

    #[test]
    fn min_display_time_holds_and_fades() {
        let frame = FRAME.as_secs_f32();
        let (at, count) = leave_time(false);
        assert_eq!(count, 1, "exactly one LeaveLoadingRequested");
        assert!(at >= 1.5 - 1e-4, "left at {at} s, before min display 1.0 + fade 0.5");
        assert!(at < 1.5 + frame + 1e-4, "left late at {at} s");

        let (at, count) = leave_time(true);
        assert_eq!(count, 1, "exactly one LeaveLoadingRequested (reduced motion)");
        assert!(at >= 1.0 - 1e-4, "left at {at} s, before min display 1.0");
        assert!(at < 1.0 + frame + 1e-4, "reduced motion must skip the fade (left at {at} s)");
    }

    #[test]
    fn boot_runs_manifests_stage_to_completion() {
        let plan = boot_plan(
            vec![stage(
                "manifests",
                StageKind::Collections(vec![CollectionKey::CharacterManifests]),
                policy(0, false),
            )],
            0.0,
            0.0,
        );
        let mut app = test_app(plan);
        let mut started = MessageCursor::<LoadingStarted>::default();
        let mut stage_started = MessageCursor::<LoadingStageStarted>::default();
        let mut completed = MessageCursor::<LoadingStageCompleted>::default();
        let mut failed = MessageCursor::<LoadingStageFailed>::default();

        app.update();
        let first: Vec<_> = drain(&app, &mut started);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].screen, LoadingScreenId::Boot);
        assert_eq!(first[0].stages, 1);
        let starts = drain(&app, &mut stage_started);
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].id, "manifests");

        let mut done = Vec::new();
        for _ in 0..MAX_IO_UPDATES {
            app.update();
            done.extend(drain(&app, &mut completed));
            assert!(drain(&app, &mut failed).is_empty(), "manifests stage failed");
            if !done.is_empty() {
                break;
            }
            std::thread::yield_now();
        }
        assert_eq!(done.len(), 1, "manifests did not load within {MAX_IO_UPDATES} updates");
        assert_eq!(done[0].id, "manifests");
        assert_eq!(done[0].items, 4, "four region manifests");
        // finish_stage runs at the next sync point (same frame, after the runner).
        app.update();
        assert!(app.world().contains_resource::<CharacterManifests>());
        let stage_state = app
            .world_mut()
            .query::<&LoadingStageState>()
            .iter(app.world())
            .next()
            .cloned()
            .expect("stage entity");
        assert_eq!(stage_state.status, StageStatus::Completed);
    }

    #[test]
    fn missing_file_blocks_then_skip_finishes() {
        let plan = boot_plan(vec![stage("broken", StageKind::Stub, policy(1, true))], 0.0, 0.0);
        let mut app = test_app(plan);
        // The stub stage gets a tracked list with one missing file as soon as it exists.
        app.add_observer(
            |add: On<Add<LoadingStageState>>, mut commands: Commands, server: Res<AssetServer>| {
                let handle = server.load::<PartsManifest>("does_not_exist.json").untyped();
                commands
                    .entity(add.entity)
                    .insert((TrackedAssets::from_handles(&server, vec![handle]), TrackedSummary::default()));
            },
        );
        let mut asset_failed = MessageCursor::<LoadingAssetFailed>::default();
        let mut retrying = MessageCursor::<LoadingStageRetrying>::default();
        let mut failed = MessageCursor::<LoadingStageFailed>::default();
        let mut skipped = MessageCursor::<LoadingStageSkipped>::default();
        let mut finished = MessageCursor::<LoadingFinished>::default();
        let mut leave = MessageCursor::<LeaveLoadingRequested>::default();

        let (mut asset_failures, mut retries, mut blocked) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..MAX_IO_UPDATES {
            app.update();
            asset_failures.extend(drain(&app, &mut asset_failed));
            retries.extend(drain(&app, &mut retrying));
            blocked.extend(drain(&app, &mut failed));
            if !blocked.is_empty() {
                break;
            }
            std::thread::yield_now();
        }
        assert_eq!(blocked.len(), 1, "stage did not block within {MAX_IO_UPDATES} updates");
        assert!(!asset_failures.is_empty(), "LoadingAssetFailed before the block");
        assert!(asset_failures.iter().all(|f| f.path == "does_not_exist.json"));
        assert_eq!(retries.len(), 1, "one automatic retry (auto_retries: 1)");
        let failure = &blocked[0];
        assert!(failure.can_skip);
        assert_eq!(failure.attempts, 1);
        assert!(
            matches!(
                failure.failure,
                StageFailure::AssetsFailed { failed: 1 } | StageFailure::Stalled { .. }
            ),
            "unexpected failure {:?}",
            failure.failure
        );
        let progress = app.world().resource::<LoadingProgress>();
        let blocked_stage = progress.blocked.as_ref().expect("progress shows the blocked stage");
        assert_eq!(blocked_stage.stage, failure.stage);
        if matches!(failure.failure, StageFailure::AssetsFailed { .. }) {
            let first_error = blocked_stage.first_error.as_deref().unwrap_or_default();
            assert!(first_error.starts_with("does_not_exist.json"), "first error: {first_error:?}");
        }

        app.world_mut()
            .resource_mut::<Messages<LoadingSkipRequested>>()
            .write(LoadingSkipRequested { stage: failure.stage });
        let (mut skips, mut finishes, mut leaves) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..5 {
            app.update();
            skips.extend(drain(&app, &mut skipped));
            finishes.extend(drain(&app, &mut finished));
            leaves.extend(drain(&app, &mut leave));
        }
        assert_eq!(skips.len(), 1);
        assert_eq!(finishes.len(), 1);
        assert_eq!(finishes[0].skipped, 1);
        assert_eq!(leaves.len(), 1);
        assert_eq!(leaves[0].screen, LoadingScreenId::Boot);
        assert!(app.world().resource::<LoadingProgress>().blocked.is_none());
    }
}
