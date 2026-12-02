//! App flow: hub -> loading -> game -> hub, plus loading and state notifications.
//! (Boot -> MainMenu and LoadingGame -> InGame are driven by `sdk::assets::loading`.)

use bevy::{prelude::*, state::state::StateTransitionEvent};

use crate::events::messages::app::{
    AppStateChanged, LoadingFinished, LoadingStage, LoadingStarted, PlayRequested, ReturnToMenuRequested,
};
use crate::sdk::input::CursorLock;
use crate::sdk::schedule::{AppState, GameSet};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (handle_flow_requests, report_app_state_changes).in_set(GameSet::Logic),
    )
    .add_systems(OnEnter(AppState::Boot), |mut started: MessageWriter<LoadingStarted>| {
        started.write(LoadingStarted { stage: LoadingStage::Menu });
    })
    .add_systems(OnExit(AppState::Boot), |mut finished: MessageWriter<LoadingFinished>| {
        finished.write(LoadingFinished { stage: LoadingStage::Menu });
    })
    .add_systems(OnEnter(AppState::LoadingGame), |mut started: MessageWriter<LoadingStarted>| {
        started.write(LoadingStarted { stage: LoadingStage::Game });
    })
    .add_systems(OnExit(AppState::LoadingGame), |mut finished: MessageWriter<LoadingFinished>| {
        finished.write(LoadingFinished { stage: LoadingStage::Game });
    })
    .add_systems(OnEnter(AppState::MainMenu), free_cursor);
}

/// The single handler for Play / Return-to-menu requests.
fn handle_flow_requests(
    mut play: MessageReader<PlayRequested>,
    mut to_menu: MessageReader<ReturnToMenuRequested>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let wants_play = play.read().count() > 0;
    let wants_menu = to_menu.read().count() > 0;
    match state.get() {
        AppState::MainMenu if wants_play => next.set_if_different(AppState::LoadingGame),
        AppState::InGame if wants_menu => next.set_if_different(AppState::MainMenu),
        _ => {}
    }
}

/// Menus use a visible, free mouse.
fn free_cursor(mut cursor: ResMut<CursorLock>) {
    cursor.wanted = false;
}

fn report_app_state_changes(
    mut transitions: MessageReader<StateTransitionEvent<AppState>>,
    mut changed: MessageWriter<AppStateChanged>,
) {
    for transition in transitions.read() {
        changed.write(AppStateChanged {
            from: transition.exited,
            to: transition.entered,
        });
    }
}
