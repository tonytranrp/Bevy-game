//! Headless tests of the state rules: pause / resume / quit (`pause.rs`) and the app flow
//! (`app_state.rs`): play, return to the menu, leaving loading screens, state-change facts,
//! game time, the mouse lock and the gameplay input context.

use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::input::InputPlugin as BevyInputPlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy::window::WindowFocused;

use super::StatePlugin;
use crate::events::EventsPlugin;
use crate::events::messages::app::{
    AppStateChanged, GamePaused, GameResumed, PauseRequested, PlayRequested, QuitRequested, ResumeRequested,
    ReturnToMenuRequested,
};
use crate::events::messages::input::CursorLockChanged;
use crate::events::messages::loading::LeaveLoadingRequested;
use crate::sdk::assets::plan::{LoadingPlan, LoadingScreenId};
use crate::sdk::input::prelude::{ContextActivity, CursorLock, GameplayInput, MenuInput};
use crate::sdk::input::{InputPlugin, gameplay_context};
use crate::sdk::schedule::{AppState, GameState, HubIntro, SchedulePlugin};
use bevy::prelude::*;

const FRAME: Duration = Duration::from_millis(16);

/// State rules plus the real input plugin (contexts follow the game state), starting in `state`.
fn state_app(state: AppState) -> App {
    let mut app = App::new();
    app.add_plugins((StatesPlugin, TimePlugin, BevyInputPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin, InputPlugin))
        .add_message::<WindowFocused>()
        .insert_resource(LoadingPlan::embedded().expect("embedded plan"))
        .add_plugins(StatePlugin);
    // `App::run` would do this: the input plugin registers its contexts in `finish`.
    app.finish();
    app.cleanup();
    app.world_mut().resource_mut::<NextState<AppState>>().set(state);
    app.update();
    app.update();
    app
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

fn game_state(app: &App) -> Option<GameState> {
    app.world().get_resource::<State<GameState>>().map(|state| *state.get())
}

fn app_state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

fn virtual_paused(app: &App) -> bool {
    app.world().resource::<Time<Virtual>>().is_paused()
}

fn cursor_wanted(app: &App) -> bool {
    app.world().resource::<CursorLock>().wanted
}

/// Sends `message` and runs two frames (handler, then the state transition).
fn request<M: Message>(app: &mut App, message: M) {
    send(app, message);
    app.update();
    app.update();
}

#[test]
fn pause_freezes_time_releases_the_mouse_and_reports() {
    let mut app = state_app(AppState::InGame);
    assert_eq!(game_state(&app), Some(GameState::Playing));
    assert!(!virtual_paused(&app));
    assert!(cursor_wanted(&app), "playing locks the mouse");

    let mut paused = MessageCursor::<GamePaused>::default();
    let mut cursor = MessageCursor::<CursorLockChanged>::default();
    request(&mut app, PauseRequested);
    assert_eq!(game_state(&app), Some(GameState::Paused));
    assert!(virtual_paused(&app), "game time is frozen");
    assert!(!cursor_wanted(&app), "the mouse is released");
    assert_eq!(drain(&app, &mut paused).iter().map(|p| p.from).collect::<Vec<_>>(), [GameState::Playing]);
    assert_eq!(drain(&app, &mut cursor).iter().map(|c| c.locked).collect::<Vec<_>>(), [false]);

    // Frozen game time does not advance while paused.
    let before = app.world().resource::<Time<Virtual>>().elapsed();
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(app.world().resource::<Time<Virtual>>().elapsed(), before);
}

#[test]
fn resume_restores_time_and_the_mouse_lock() {
    let mut app = state_app(AppState::InGame);
    request(&mut app, PauseRequested);
    let mut resumed = MessageCursor::<GameResumed>::default();
    let mut cursor = MessageCursor::<CursorLockChanged>::default();
    // Skip the facts of the pause itself (still kept for one more update).
    drain(&app, &mut resumed);
    drain(&app, &mut cursor);
    request(&mut app, ResumeRequested);
    assert_eq!(game_state(&app), Some(GameState::Playing));
    assert!(!virtual_paused(&app));
    assert!(cursor_wanted(&app));
    assert_eq!(drain(&app, &mut resumed).len(), 1);
    assert_eq!(drain(&app, &mut cursor).iter().map(|c| c.locked).collect::<Vec<_>>(), [true]);
}

#[test]
fn requests_in_the_wrong_state_do_nothing() {
    let mut app = state_app(AppState::InGame);
    let mut paused = MessageCursor::<GamePaused>::default();
    let mut resumed = MessageCursor::<GameResumed>::default();
    request(&mut app, ResumeRequested);
    assert_eq!(game_state(&app), Some(GameState::Playing));
    assert!(drain(&app, &mut resumed).is_empty(), "resume while playing");
    request(&mut app, PauseRequested);
    request(&mut app, PauseRequested);
    assert_eq!(game_state(&app), Some(GameState::Paused));
    assert_eq!(drain(&app, &mut paused).len(), 1, "pause while paused does not pause again");

    // Outside the game there is no GameState: pause requests are ignored.
    let mut menu = state_app(AppState::MainMenu);
    request(&mut menu, PauseRequested);
    assert_eq!(game_state(&menu), None);
    assert_eq!(app_state(&menu), AppState::MainMenu);
}

#[test]
fn focus_loss_pauses_the_game() {
    let mut app = state_app(AppState::InGame);
    let window = app.world_mut().spawn_empty().id();
    request(&mut app, WindowFocused { window, focused: true });
    assert_eq!(game_state(&app), Some(GameState::Playing), "gaining focus does nothing");
    request(&mut app, WindowFocused { window, focused: false });
    assert_eq!(game_state(&app), Some(GameState::Paused));
}

#[test]
fn quit_exits_from_any_state() {
    for state in [AppState::Boot, AppState::MainMenu, AppState::LoadingGame, AppState::InGame, AppState::LoadingRegion]
    {
        let mut app = state_app(state);
        let mut exits = MessageCursor::<AppExit>::default();
        send(&mut app, QuitRequested);
        app.update();
        assert_eq!(drain(&app, &mut exits), [AppExit::Success], "{state:?}");
    }
}

#[test]
fn gameplay_input_is_off_while_paused_and_menu_input_on() {
    let mut app = state_app(AppState::InGame);
    let player = app.world_mut().spawn(gameplay_context()).id();
    app.update();
    let gameplay_active =
        |app: &App| app.world().get::<ContextActivity<GameplayInput>>(player).map(|activity| **activity);
    let menu_active = |app: &mut App| {
        let mut menus = app.world_mut().query::<&ContextActivity<MenuInput>>();
        menus.iter(app.world()).map(|activity| **activity).collect::<Vec<_>>()
    };
    assert_eq!(gameplay_active(&app), Some(true));
    assert_eq!(menu_active(&mut app), [false]);

    request(&mut app, PauseRequested);
    assert_eq!(gameplay_active(&app), Some(false), "move / look / fire are dropped while paused");
    assert_eq!(menu_active(&mut app), [true]);

    request(&mut app, ResumeRequested);
    assert_eq!(gameplay_active(&app), Some(true));
    assert_eq!(menu_active(&mut app), [false]);
}

#[test]
fn main_menu_from_pause_unfreezes_time_and_frees_the_mouse() {
    let mut app = state_app(AppState::InGame);
    request(&mut app, PauseRequested);
    assert!(virtual_paused(&app));
    request(&mut app, ReturnToMenuRequested);
    assert_eq!(app_state(&app), AppState::MainMenu);
    assert_eq!(
        app.world().get_resource::<State<HubIntro>>().map(|intro| *intro.get()),
        Some(HubIntro::Ready),
        "no cinematic on the return trip"
    );
    assert!(!virtual_paused(&app), "game time is never left frozen");
    assert!(!cursor_wanted(&app), "menus use a free mouse");
    assert_eq!(game_state(&app), None);
}

#[test]
fn play_and_return_requests_follow_the_flow() {
    let mut app = state_app(AppState::MainMenu);
    let mut changes = MessageCursor::<AppStateChanged>::default();
    drain(&app, &mut changes);
    let mut seen: Vec<(Option<AppState>, Option<AppState>)> = Vec::new();
    let mut step = |app: &mut App, changes: &mut MessageCursor<AppStateChanged>| {
        seen.extend(drain(app, changes).iter().map(|c| (c.from, c.to)));
    };

    request(&mut app, ReturnToMenuRequested);
    step(&mut app, &mut changes);
    assert_eq!(app_state(&app), AppState::MainMenu, "return in the menu is ignored");

    request(&mut app, PlayRequested);
    step(&mut app, &mut changes);
    assert_eq!(app_state(&app), AppState::LoadingGame);
    request(&mut app, PlayRequested);
    step(&mut app, &mut changes);
    assert_eq!(app_state(&app), AppState::LoadingGame, "play while loading is ignored");

    request(&mut app, LeaveLoadingRequested { screen: LoadingScreenId::EnteringWorld });
    step(&mut app, &mut changes);
    assert_eq!(app_state(&app), AppState::InGame);
    request(&mut app, PlayRequested);
    step(&mut app, &mut changes);
    assert_eq!(app_state(&app), AppState::InGame, "play in the game is ignored");

    assert_eq!(
        seen,
        [
            (Some(AppState::MainMenu), Some(AppState::LoadingGame)),
            (Some(AppState::LoadingGame), Some(AppState::InGame)),
        ]
    );
}

#[test]
fn region_loading_returns_to_the_game() {
    let mut app = state_app(AppState::LoadingRegion);
    request(&mut app, LeaveLoadingRequested { screen: LoadingScreenId::Boot });
    assert_eq!(app_state(&app), AppState::LoadingRegion, "a request for another screen is stale");
    request(&mut app, LeaveLoadingRequested { screen: LoadingScreenId::EnteringRegion });
    assert_eq!(app_state(&app), AppState::InGame);
}
