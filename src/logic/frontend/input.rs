//! "PRESS ANY KEY": the `TitleInput` context exists from the title moment until its loading
//! screen is left; its `Continue` action (any key, mouse button or gamepad button) becomes a
//! `ContinueRequested` order (handled by `logic/loading`).

use bevy::prelude::*;

use crate::events::messages::frontend::{ContinueRequested, TitleMomentStarted};
use crate::sdk::input::prelude::{Continue, Start, TitleInput};
use crate::sdk::input::spawn_title_actions;
use crate::sdk::schedule::GameSet;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(request_continue_from_input).add_systems(
        Update,
        spawn_title_input
            .in_set(GameSet::Logic)
            .run_if(on_message::<TitleMomentStarted>),
    );
}

/// Spawns the title context once per title moment, scoped to its loading state.
fn spawn_title_input(
    mut commands: Commands,
    mut started: MessageReader<TitleMomentStarted>,
    contexts: Query<(), With<TitleInput>>,
) {
    let Some(title) = started.read().last() else {
        return;
    };
    if !contexts.is_empty() {
        return;
    }
    let context = commands
        .spawn((
            Name::new("TitleInput"),
            TitleInput,
            DespawnOnExit(title.screen.loading_state()),
        ))
        .id();
    spawn_title_actions(&mut commands, context);
}

/// Any key on the title moment: ask to continue.
fn request_continue_from_input(_continue: On<Start<Continue>>, mut requests: MessageWriter<ContinueRequested>) {
    requests.write(ContinueRequested);
}
