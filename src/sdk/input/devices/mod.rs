//! Which device the player is using right now ([`ActiveInputDevice`]), so prompts can follow it
//! (`logic/input` reports changes as `InputDeviceChanged`).
//!
//! A key, a mouse button, the mouse wheel or mouse motion means keyboard / mouse; a gamepad
//! button (triggers included) means gamepad. Gamepad sticks are not counted: a drifting stick would
//! flip the prompts while the player uses the mouse.

use bevy::input::InputSystems;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

/// A kind of input device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputDevice {
    #[default]
    KeyboardMouse,
    Gamepad,
}

/// The device used last (keyboard / mouse until a gamepad button is pressed).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActiveInputDevice(pub InputDevice);

/// Pure: the device after a frame in which the keyboard / mouse and / or a gamepad were used.
/// Both in one frame keeps the current device (no flicker).
pub fn next_device(current: InputDevice, keyboard_mouse_used: bool, gamepad_used: bool) -> InputDevice {
    match (keyboard_mouse_used, gamepad_used) {
        (true, false) => InputDevice::KeyboardMouse,
        (false, true) => InputDevice::Gamepad,
        _ => current,
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<ActiveInputDevice>().add_systems(PreUpdate, track_active_device.after(InputSystems));
}

/// Updates [`ActiveInputDevice`] from this frame's raw input (written only when it changes).
fn track_active_device(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    gamepads: Query<&Gamepad>,
    mut active: ResMut<ActiveInputDevice>,
) {
    let keyboard_mouse = keys.get_just_pressed().next().is_some()
        || mouse.get_just_pressed().next().is_some()
        || motion.delta != Vec2::ZERO
        || scroll.delta != Vec2::ZERO;
    let gamepad = gamepads.iter().any(|gamepad| gamepad.get_just_pressed().next().is_some());
    let next = next_device(active.0, keyboard_mouse, gamepad);
    active.set_if_neq(ActiveInputDevice(next));
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::InputPlugin as BevyInputPlugin;

    use super::*;

    #[test]
    fn next_device_follows_the_used_device_and_ignores_ties() {
        use InputDevice::{Gamepad, KeyboardMouse};
        assert_eq!(next_device(KeyboardMouse, false, true), Gamepad);
        assert_eq!(next_device(Gamepad, true, false), KeyboardMouse);
        assert_eq!(next_device(Gamepad, false, false), Gamepad);
        assert_eq!(next_device(Gamepad, true, true), Gamepad);
        assert_eq!(next_device(KeyboardMouse, true, true), KeyboardMouse);
    }

    #[test]
    fn a_gamepad_button_switches_and_a_key_switches_back() {
        let mut app = App::new();
        app.add_plugins(BevyInputPlugin).add_plugins(plugin);
        app.update();
        assert_eq!(app.world().resource::<ActiveInputDevice>().0, InputDevice::KeyboardMouse);

        let pad = app.world_mut().spawn(Gamepad::default()).id();
        app.world_mut().get_mut::<Gamepad>(pad).expect("gamepad").digital_mut().press(GamepadButton::South);
        // Run only our system so Bevy's gamepad update does not clear the press first.
        app.world_mut().run_system_once(track_active_device).expect("runs");
        assert_eq!(app.world().resource::<ActiveInputDevice>().0, InputDevice::Gamepad);

        app.world_mut().get_mut::<Gamepad>(pad).expect("gamepad").digital_mut().clear();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.world_mut().run_system_once(track_active_device).expect("runs");
        assert_eq!(app.world().resource::<ActiveInputDevice>().0, InputDevice::KeyboardMouse);
    }
}
