//! Input contexts and actions. Actions name *what* the player does, never which key.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

/// Context on the player entity, active while `GameState::Playing`.
#[derive(Component, Debug, Default, Clone)]
pub struct GameplayInput;

/// Global context, active while `GameState::Paused` (menus).
#[derive(Component, Debug, Default, Clone)]
pub struct MenuInput;

/// Walk direction: x = right, y = forward. Range -1..1.
#[derive(InputAction)]
#[action_output(Vec2)]
pub struct Move;

/// Look delta this frame: mouse pixels (gamepad stick is scaled to match).
#[derive(InputAction)]
#[action_output(Vec2)]
pub struct Look;

/// Held to sprint.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Sprint;

/// Zoom steps: > 0 narrows the FOV (zoom in), < 0 widens it.
#[derive(InputAction)]
#[action_output(f32)]
pub struct Zoom;

/// Pressed once to pause the game.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Pause;

/// Pressed once in a menu to go back / resume.
#[derive(InputAction)]
#[action_output(bool)]
pub struct MenuBack;

/// Global context, active while `AppState::MainMenu` (the hub).
#[derive(Component, Debug, Default, Clone)]
pub struct HubInput;

/// Pressed once in the hub: toggle ready.
#[derive(InputAction)]
#[action_output(bool)]
pub struct HubConfirm;

/// Pressed once in the hub: cancel ready / countdown.
#[derive(InputAction)]
#[action_output(bool)]
pub struct HubBack;
