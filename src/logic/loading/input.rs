//! Keyboard / gamepad for the loading error panel: the `LoadingInput` context exists
//! only while a stage is blocked, and its actions turn into retry / skip / quit orders.

use bevy::prelude::*;

use crate::events::messages::{
    app::QuitRequested,
    loading::{LoadingRetryRequested, LoadingSkipRequested},
};
use crate::sdk::input::prelude::{LoadingBack, LoadingConfirm, LoadingInput, LoadingSkip, Start};
use crate::sdk::input::spawn_loading_actions;
use crate::sdk::schedule::GameSet;

use super::LoadingSystems;
use super::progress::LoadingProgress;
use super::run::ActiveLoading;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(request_retry_from_input)
        .add_observer(request_skip_from_input)
        .add_observer(request_quit_from_input)
        .add_systems(
            Update,
            sync_loading_input_context
                .in_set(GameSet::Logic)
                .after(LoadingSystems)
                .run_if(resource_exists::<ActiveLoading>.and_then(resource_exists_and_changed::<LoadingProgress>)),
        );
}

/// Spawns the `LoadingInput` context while a stage is blocked, despawns it otherwise.
/// Actions and bindings are linked to the context (`Actions` / `Bindings` use
/// `linked_spawn` in `bevy_enhanced_input` 0.27), so they despawn with it.
fn sync_loading_input_context(
    mut commands: Commands,
    progress: Res<LoadingProgress>,
    active: Res<ActiveLoading>,
    contexts: Query<Entity, With<LoadingInput>>,
) {
    match (progress.blocked.is_some(), contexts.is_empty()) {
        (true, true) => {
            let context = commands
                .spawn((
                    Name::new("LoadingInput"),
                    LoadingInput,
                    DespawnOnExit(active.screen.loading_state()),
                ))
                .id();
            spawn_loading_actions(&mut commands, context);
        }
        (false, false) => {
            for context in &contexts {
                commands.entity(context).despawn();
            }
        }
        _ => {}
    }
}

/// Retry key: retry the blocked stage.
fn request_retry_from_input(
    _confirm: On<Start<LoadingConfirm>>,
    progress: Option<Res<LoadingProgress>>,
    mut retry: MessageWriter<LoadingRetryRequested>,
) {
    let Some(blocked) = progress.as_ref().and_then(|progress| progress.blocked.as_ref()) else {
        return;
    };
    retry.write(LoadingRetryRequested { stage: blocked.stage });
}

/// Skip key: skip the blocked stage, when it may be skipped.
fn request_skip_from_input(
    _skip: On<Start<LoadingSkip>>,
    progress: Option<Res<LoadingProgress>>,
    mut skip: MessageWriter<LoadingSkipRequested>,
) {
    let Some(blocked) = progress.as_ref().and_then(|progress| progress.blocked.as_ref()) else {
        return;
    };
    if blocked.can_skip {
        skip.write(LoadingSkipRequested { stage: blocked.stage });
    }
}

/// Back key on the error panel: quit the game.
fn request_quit_from_input(_back: On<Start<LoadingBack>>, mut quit: MessageWriter<QuitRequested>) {
    quit.write(QuitRequested);
}
