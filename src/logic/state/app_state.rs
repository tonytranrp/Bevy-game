//! Boot flow and app-state notifications.

use bevy::{prelude::*, state::state::StateTransitionEvent};

use crate::events::messages::app::AppStateChanged;
use crate::sdk::schedule::{AppState, GameSet};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Boot), boot_into_game)
        .add_systems(Update, report_app_state_changes.in_set(GameSet::Logic));
}

/// No main menu yet: go straight into the game.
fn boot_into_game(mut next: ResMut<NextState<AppState>>) {
    next.set_if_different(AppState::InGame);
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
