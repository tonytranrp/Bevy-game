//! Pause rules.
//!
//! While paused:
//! - gameplay input is off (its context is inactive), so move/look/fire are dropped, not queued;
//! - game time (`Time<Virtual>`) is frozen, so movement, physics, cloth and animation stop;
//! - menu input is on and the mouse is released;
//! - UI, settings, saving and quitting keep working.

use bevy::{prelude::*, window::WindowFocused};
use bevy_enhanced_input::prelude::*;

use crate::events::messages::{
    app::{GamePaused, GameResumed, PauseRequested, QuitRequested, ResumeRequested},
    input::CursorLockChanged,
};
use crate::sdk::input::{CursorLock, MenuBack, Pause};
use crate::sdk::schedule::{AppState, GameSet, GameState};

pub(super) fn plugin(app: &mut App) {
    app.add_observer(request_pause_from_input)
        .add_observer(request_resume_from_input)
        .add_systems(
            Update,
            (
                request_pause_on_focus_loss.run_if(in_state(GameState::Playing)),
                handle_app_requests,
            )
                .chain()
                .in_set(GameSet::Logic),
        )
        .add_systems(OnEnter(GameState::Paused), enter_paused)
        .add_systems(OnEnter(GameState::Playing), enter_playing)
        .add_systems(
            OnTransition {
                exited: GameState::Paused,
                entered: GameState::Playing,
            },
            report_resumed,
        )
        .add_systems(OnExit(AppState::InGame), leave_game);
}

fn request_pause_from_input(_pause: On<Start<Pause>>, mut requests: MessageWriter<PauseRequested>) {
    requests.write(PauseRequested);
}

fn request_resume_from_input(_back: On<Start<MenuBack>>, mut requests: MessageWriter<ResumeRequested>) {
    requests.write(ResumeRequested);
}

/// Alt-Tab or clicking another window pauses the game.
fn request_pause_on_focus_loss(
    mut focus: MessageReader<WindowFocused>,
    mut requests: MessageWriter<PauseRequested>,
) {
    if focus.read().any(|event| !event.focused) {
        requests.write(PauseRequested);
    }
}

/// The single handler for pause / resume / quit requests.
fn handle_app_requests(
    mut pause: MessageReader<PauseRequested>,
    mut resume: MessageReader<ResumeRequested>,
    mut quit: MessageReader<QuitRequested>,
    state: Option<Res<State<GameState>>>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    let wants_pause = pause.read().count() > 0;
    let wants_resume = resume.read().count() > 0;
    if quit.read().count() > 0 {
        exit.write(AppExit::Success);
        return;
    }
    let Some(state) = state else { return };
    match state.get() {
        GameState::Playing if wants_pause => next.set_if_different(GameState::Paused),
        GameState::Paused if wants_resume => next.set_if_different(GameState::Playing),
        _ => {}
    }
}

fn enter_paused(
    mut time: ResMut<Time<Virtual>>,
    mut cursor: ResMut<CursorLock>,
    mut paused: MessageWriter<GamePaused>,
    mut cursor_changed: MessageWriter<CursorLockChanged>,
) {
    time.pause();
    cursor.wanted = false;
    paused.write(GamePaused { from: GameState::Playing });
    cursor_changed.write(CursorLockChanged { locked: false });
}

fn enter_playing(
    mut time: ResMut<Time<Virtual>>,
    mut cursor: ResMut<CursorLock>,
    mut cursor_changed: MessageWriter<CursorLockChanged>,
) {
    time.unpause();
    cursor.wanted = true;
    cursor_changed.write(CursorLockChanged { locked: true });
}

fn report_resumed(mut resumed: MessageWriter<GameResumed>) {
    resumed.write(GameResumed);
}

/// Leaving the game (e.g. "Main menu" from the pause screen): never leave
/// game time frozen or the mouse trapped.
fn leave_game(mut time: ResMut<Time<Virtual>>, mut cursor: ResMut<CursorLock>) {
    time.unpause();
    cursor.wanted = false;
}
