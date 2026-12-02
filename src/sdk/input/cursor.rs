//! Mouse lock policy for the primary window.
//!
//! Game rules decide *whether* the mouse should be locked (`CursorLock::wanted`);
//! this module applies it to the window, releases it when the window loses
//! focus, and re-locks it only on an intentional click.

use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused},
};

/// Whether gameplay currently wants the mouse locked and hidden.
#[derive(Resource, Debug, Default)]
pub struct CursorLock {
    pub wanted: bool,
}

pub(super) struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CursorLock>().add_systems(
            PreUpdate,
            (
                apply_cursor_lock.run_if(resource_changed::<CursorLock>),
                release_on_focus_loss,
                relock_on_click,
            )
                .chain(),
        );
    }
}

fn set_locked(cursor: &mut CursorOptions, locked: bool) {
    cursor.grab_mode = if locked { CursorGrabMode::Locked } else { CursorGrabMode::None };
    cursor.visible = !locked;
}

fn apply_cursor_lock(lock: Res<CursorLock>, mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    set_locked(&mut cursor, lock.wanted);
}

fn release_on_focus_loss(
    mut focus: MessageReader<WindowFocused>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if focus.read().any(|event| !event.focused) {
        set_locked(&mut cursor, false);
    }
}

/// Never trap the pointer just because focus returned: wait for a click.
fn relock_on_click(
    lock: Res<CursorLock>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if lock.wanted && cursor.grab_mode == CursorGrabMode::None && mouse.just_pressed(MouseButton::Left) {
        set_locked(&mut cursor, true);
    }
}
