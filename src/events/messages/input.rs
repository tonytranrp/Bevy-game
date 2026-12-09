//! Input devices, bindings and the mouse lock.

use bevy::prelude::*;

use crate::sdk::input::rebind::RebindRefusal;

/// Order: change one action's binding (from the controls menu). One handler: `logic/input`.
/// Answered by `BindingsChanged` or `RebindRefused`.
#[derive(Message, Debug, Clone)]
pub struct RebindRequested {
    /// Stable action id, e.g. `gameplay.jump` (see `sdk::input::bindings::button_actions`).
    pub action: String,
    /// `key:<KeyCode>`, `mouse:<MouseButton>`, `pad:<GamepadButton>` (replaces the action's bindings of
    /// that device kind), or `clear:keyboard_mouse` / `clear:gamepad`. Grammar: `sdk::input::rebind`.
    pub binding: String,
}

/// Fact: a `RebindRequested` was refused; nothing changed.
#[derive(Message, Debug, Clone)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct RebindRefused {
    /// The requested action id (as sent).
    pub action: String,
    /// The requested binding text (as sent).
    pub binding: String,
    /// Why (unknown action, not rebindable, bad binding text, conflict, last binding).
    pub reason: RebindRefusal,
}

/// Fact: the mouse was locked (gameplay) or released (menus).
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct CursorLockChanged {
    pub locked: bool,
}

pub use crate::sdk::input::devices::InputDevice;

/// Fact: the player switched device (on-screen prompts should follow). Sent by `logic/input` when
/// `sdk::input::devices::ActiveInputDevice` changes.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct InputDeviceChanged {
    pub device: InputDevice,
}

/// Fact: bindings changed (prompts and hints should be rebuilt).
#[derive(Message, Debug, Clone, Copy)]
pub struct BindingsChanged;
