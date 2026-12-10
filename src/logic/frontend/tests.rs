//! Headless flow tests of the front-end rules: boot -> title moment -> continue -> lobby intro
//! -> ready, the return trip, ignored presses and the reduced-motion path.
//! Real loading runner, flow handler and intro rules; the cinematic's `HandoffFinished` is sent
//! by the test (the scene is not part of these tests).

use std::time::Duration;

use bevy::asset::AssetPlugin;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy::window::WindowFocused;

use crate::events::EventsPlugin;
use crate::events::messages::app::ReturnToMenuRequested;
use crate::events::messages::frontend::{ContinueRequested, HandoffFinished, HandoffStarted, TitleMomentStarted};
use crate::events::messages::loading::LeaveLoadingRequested;
use crate::logic::loading::LoadingPlugin;
use crate::logic::state::StatePlugin;
use crate::sdk::assets::frontend::FrontEndTuning;
use crate::sdk::assets::plan::{
    FailurePolicy, LoadingPlan, LoadingScreenId, ScreenExit, ScreenPlan, StageKind, StagePlan,
};
use crate::sdk::input::CursorLock;
use crate::sdk::schedule::{AppState, HubIntro, SchedulePlugin};
use crate::sdk::settings::AccessibilitySettings;

/// Real time per `app.update()`.
const FRAME: Duration = Duration::from_millis(100);
/// Boot's minimum display time in these tests (s).
const MIN_DISPLAY_SECS: f32 = 1.0;

fn stub_stage(id: &str) -> StagePlan {
    StagePlan {
        id: id.to_owned(),
        label: id.to_owned(),
        headline: id.to_owned(),
        kind: StageKind::Stub,
        weight: 1.0,
        after: Vec::new(),
        enabled: true,
        show_in_checklist: true,
        show_item_counts: false,
        failure: FailurePolicy { auto_retries: 0, retry_delay_secs: 0.0, stall_timeout_secs: 30.0, skippable: false },
    }
}

fn screen(screen: LoadingScreenId, exit: ScreenExit, min_display_secs: f32) -> ScreenPlan {
    ScreenPlan {
        screen,
        min_display_secs,
        fade_in_secs: 0.0,
        fade_out_secs: 0.0,
        exit,
        stages: vec![stub_stage("stub")],
    }
}

/// Stub stages only: Boot hands off (`AwaitContinue`), "Entering the world" fades.
fn plan() -> LoadingPlan {
    let mut plan = LoadingPlan::embedded().expect("embedded plan is valid");
    plan.screens = vec![
        screen(LoadingScreenId::Boot, ScreenExit::AwaitContinue, MIN_DISPLAY_SECS),
        screen(LoadingScreenId::EnteringWorld, ScreenExit::Fade, 0.0),
    ];
    plan
}

fn test_app(reduced_motion: bool) -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin))
        .add_plugins((crate::sdk::assets::loaders::plugin, crate::sdk::assets::tracking::plugin))
        .add_message::<WindowFocused>()
        .init_resource::<CursorLock>()
        .insert_resource(AccessibilitySettings { reduced_motion, ..Default::default() })
        .insert_resource(
            FrontEndTuning::parse(<FrontEndTuning as crate::sdk::assets::embedded::EmbeddedConfig>::config_text())
                .expect("valid tuning"),
        )
        .insert_resource(plan())
        .add_plugins((LoadingPlugin, StatePlugin, super::plugin));
    app
}

fn app_state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

fn intro(app: &App) -> Option<HubIntro> {
    app.world().get_resource::<State<HubIntro>>().map(|intro| *intro.get())
}

fn now(app: &App) -> f32 {
    app.world().resource::<Time<Real>>().elapsed_secs()
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

/// Messages of type `M` written since the cursor last read.
fn count<M: Message>(app: &App, cursor: &mut MessageCursor<M>) -> usize {
    cursor.read(app.world().resource::<Messages<M>>()).count()
}

/// Steps until the title moment starts; returns the real time it started.
fn run_to_title_moment(app: &mut App, titles: &mut MessageCursor<TitleMomentStarted>) -> f32 {
    for _ in 0..100 {
        app.update();
        if count(app, titles) > 0 {
            return now(app);
        }
    }
    panic!("the title moment never started");
}

/// Steps until the app is in the main menu; returns the real time.
fn run_to_menu(app: &mut App, max_frames: usize) -> f32 {
    for _ in 0..max_frames {
        app.update();
        if app_state(app) == AppState::MainMenu {
            return now(app);
        }
    }
    panic!("never reached the main menu");
}

/// Counts the flow messages across updates (messages only live for two updates).
#[derive(Default)]
struct Tally {
    titles: MessageCursor<TitleMomentStarted>,
    leaves: MessageCursor<LeaveLoadingRequested>,
    handoffs: MessageCursor<HandoffStarted>,
    title_count: usize,
    leave_count: usize,
    handoff_count: usize,
}

impl Tally {
    /// Runs `frames` updates, counting after each.
    fn run(&mut self, app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
            self.title_count += count(app, &mut self.titles);
            self.leave_count += count(app, &mut self.leaves);
            self.handoff_count += count(app, &mut self.handoffs);
        }
    }
}

#[test]
fn boot_waits_for_continue_then_plays_the_intro() {
    let mut app = test_app(false);
    let mut tally = Tally::default();

    // Minimum display time + 5 s of title moment without input.
    tally.run(&mut app, 65);
    assert_eq!(tally.title_count, 1, "the title moment starts once");
    assert_eq!(app_state(&app), AppState::Boot);
    assert_eq!(tally.leave_count, 0, "no leave request without a key press");

    send(&mut app, ContinueRequested);
    tally.run(&mut app, 3);
    assert_eq!((app_state(&app), intro(&app)), (AppState::MainMenu, Some(HubIntro::Cinematic)));
    assert_eq!(tally.leave_count, 1, "exactly one leave request");
    assert_eq!(tally.handoff_count, 1, "the cinematic starts once");

    // A second press during the cinematic is ignored (no skip, no second hand-off).
    send(&mut app, ContinueRequested);
    tally.run(&mut app, 10);
    assert_eq!((app_state(&app), intro(&app)), (AppState::MainMenu, Some(HubIntro::Cinematic)));
    assert_eq!((tally.leave_count, tally.handoff_count), (1, 1));

    send(&mut app, HandoffFinished);
    tally.run(&mut app, 2);
    assert_eq!(intro(&app), Some(HubIntro::Ready));
    assert_eq!((tally.title_count, tally.leave_count, tally.handoff_count), (1, 1, 1));
}

#[test]
fn early_presses_wait_and_presses_before_the_title_moment_are_dropped() {
    let mut app = test_app(false);
    let mut titles = MessageCursor::<TitleMomentStarted>::default();
    let delay = app.world().resource::<FrontEndTuning>().input_delay_secs(false);

    // A press while still loading (before the title moment) is dropped.
    app.update();
    send(&mut app, ContinueRequested);
    let title_at = run_to_title_moment(&mut app, &mut titles);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(app_state(&app), AppState::Boot, "a press from before the title moment never counts");

    // A press right at the title moment waits for the title clip (input delay), then counts.
    let mut app = test_app(false);
    let mut titles = MessageCursor::<TitleMomentStarted>::default();
    let title_at_2 = run_to_title_moment(&mut app, &mut titles);
    send(&mut app, ContinueRequested);
    let left_at = run_to_menu(&mut app, 100);
    let waited = left_at - title_at_2;
    let frame = FRAME.as_secs_f32();
    assert!(waited >= delay - 1e-4, "left {waited} s after the title moment, before the {delay} s delay");
    assert!(waited <= delay + 3.0 * frame, "left late: {waited} s");
    assert!(title_at > 0.0);
}

#[test]
fn watchdog_makes_the_lobby_ready_without_the_cinematic() {
    let mut app = test_app(false);
    let mut titles = MessageCursor::<TitleMomentStarted>::default();
    let timeout = app.world().resource::<FrontEndTuning>().handoff_timeout_secs;
    run_to_title_moment(&mut app, &mut titles);
    for _ in 0..20 {
        app.update();
    }
    send(&mut app, ContinueRequested);
    let menu_at = run_to_menu(&mut app, 5);
    let mut ready_at = None;
    for _ in 0..200 {
        app.update();
        if intro(&app) == Some(HubIntro::Ready) {
            ready_at = Some(now(&app));
            break;
        }
    }
    let ready_at = ready_at.expect("the watchdog made the lobby ready");
    assert!(ready_at - menu_at >= timeout - 0.2, "ready after {} s, timeout {timeout} s", ready_at - menu_at);
}

#[test]
fn return_trip_goes_straight_to_ready() {
    let mut app = test_app(false);
    let mut tally = Tally::default();
    tally.run(&mut app, 1);
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::InGame);
    tally.run(&mut app, 2);
    assert_eq!(app_state(&app), AppState::InGame);

    send(&mut app, ReturnToMenuRequested);
    tally.run(&mut app, 3);
    assert_eq!((app_state(&app), intro(&app)), (AppState::MainMenu, Some(HubIntro::Ready)), "no cinematic");
    assert_eq!(tally.handoff_count, 0);
}

#[test]
fn reduced_motion_flow_completes_sooner() {
    let mut app = test_app(true);
    let mut titles = MessageCursor::<TitleMomentStarted>::default();
    let tuning = app.world().resource::<FrontEndTuning>().clone();
    let delay = tuning.input_delay_secs(true);
    assert!(delay < tuning.input_delay_secs(false));

    let title_at = run_to_title_moment(&mut app, &mut titles);
    send(&mut app, ContinueRequested);
    let left_at = run_to_menu(&mut app, 100);
    assert!(
        left_at - title_at <= delay + 3.0 * FRAME.as_secs_f32(),
        "reduced motion: left after {} s",
        left_at - title_at
    );
    assert_eq!(intro(&app), Some(HubIntro::Cinematic));
    send(&mut app, HandoffFinished);
    app.update();
    app.update();
    assert_eq!(intro(&app), Some(HubIntro::Ready));
}
