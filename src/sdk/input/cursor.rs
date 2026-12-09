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

#[cfg(test)]
mod tests {
    use bevy::window::WindowFocused;

    use super::*;

    /// The cursor plugin with a fake primary window (no windowing backend).
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<WindowFocused>().init_resource::<ButtonInput<MouseButton>>().add_plugins(CursorPlugin);
        let window = app.world_mut().spawn((PrimaryWindow, CursorOptions::default())).id();
        app.update();
        (app, window)
    }

    fn locked(app: &App, window: Entity) -> bool {
        let cursor = app.world().get::<CursorOptions>(window).expect("cursor options");
        assert_eq!(cursor.visible, cursor.grab_mode == CursorGrabMode::None, "hidden exactly when locked");
        cursor.grab_mode == CursorGrabMode::Locked
    }

    fn want(app: &mut App, wanted: bool) {
        app.world_mut().resource_mut::<CursorLock>().wanted = wanted;
        app.update();
    }

    fn focus(app: &mut App, window: Entity, focused: bool) {
        app.world_mut().resource_mut::<Messages<WindowFocused>>().write(WindowFocused { window, focused });
        app.update();
    }

    fn click(app: &mut App, button: MouseButton) {
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(button);
        app.update();
        let mut input = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        input.release(button);
        input.clear();
    }

    #[test]
    fn wanted_lock_is_applied_and_released() {
        let (mut app, window) = app();
        assert!(!locked(&app, window), "free by default");
        want(&mut app, true);
        assert!(locked(&app, window));
        want(&mut app, false);
        assert!(!locked(&app, window));
    }

    #[test]
    fn focus_loss_releases_and_focus_gain_does_not_relock() {
        let (mut app, window) = app();
        want(&mut app, true);
        focus(&mut app, window, false);
        assert!(!locked(&app, window), "released on focus loss");
        focus(&mut app, window, true);
        assert!(!locked(&app, window), "never trapped just because focus returned");
        app.update();
        assert!(!locked(&app, window));
    }

    #[test]
    fn only_a_left_click_relocks_and_only_when_wanted() {
        let (mut app, window) = app();
        want(&mut app, true);
        focus(&mut app, window, false);
        click(&mut app, MouseButton::Right);
        assert!(!locked(&app, window), "a right click does not re-lock");
        click(&mut app, MouseButton::Left);
        assert!(locked(&app, window), "a left click re-locks");

        want(&mut app, false);
        click(&mut app, MouseButton::Left);
        assert!(!locked(&app, window), "a click in a menu (lock not wanted) keeps the mouse free");
    }
}
