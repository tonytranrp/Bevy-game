//! Input devices, bindings and the mouse lock.

use bevy::prelude::*;

/// Order: change one action's binding (from the controls menu).
#[derive(Message, Debug, Clone)]
pub struct RebindRequested {
    pub action: String,
    pub binding: String,
}

/// Fact: the mouse was locked (gameplay) or released (menus).
#[derive(Message, Debug, Clone, Copy)]
pub struct CursorLockChanged {
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputDevice {
    KeyboardMouse,
    Gamepad,
}

/// Fact: the player switched device (on-screen prompts should follow).
#[derive(Message, Debug, Clone, Copy)]
pub struct InputDeviceChanged {
    pub device: InputDevice,
}

/// Fact: bindings changed (prompts and hints should be rebuilt).
#[derive(Message, Debug, Clone, Copy)]
pub struct BindingsChanged;
