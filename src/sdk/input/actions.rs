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

/// Pressed once: toggles walking (the default gait is a run; a gamepad walks by tilting the stick less).
#[derive(InputAction)]
#[action_output(bool)]
pub struct WalkToggle;

/// Held to jump (the character controller decides take-off and how long a held jump keeps rising).
#[derive(InputAction)]
#[action_output(bool)]
pub struct Jump;

/// Held to crouch.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Crouch;

/// Camera zoom steps: > 0 moves the camera closer (shorter boom), < 0 farther.
#[derive(InputAction)]
#[action_output(f32)]
pub struct Zoom;

/// Pressed once: swing the camera behind the Sentinel.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Recenter;

/// Pressed once: move the camera to the other shoulder (right -> left -> centre).
#[derive(InputAction)]
#[action_output(bool)]
pub struct SwitchShoulder;

/// Held: shoulder aim (closer camera, crosshair, strafe facing).
#[derive(InputAction)]
#[action_output(bool)]
pub struct Aim;

/// `--features dev`: pressed once to toggle the free-fly debug camera.
#[cfg(feature = "dev")]
#[derive(InputAction)]
#[action_output(bool)]
pub struct DevFreeCam;

/// Pressed once to pause the game.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Pause;

/// Pressed once in a menu to go back / resume.
#[derive(InputAction)]
#[action_output(bool)]
pub struct MenuBack;

/// Context of the boot title moment ("PRESS ANY KEY"). Active while it exists: `logic/frontend`
/// spawns it when the title moment starts; it is despawned when the boot screen is left.
#[derive(Component, Debug, Default, Clone)]
pub struct TitleInput;

/// Pressed once on the title moment (any key, mouse button or gamepad button): continue.
#[derive(InputAction, Debug)]
#[action_output(bool)]
pub struct Continue;

/// Global context of the hub, active while `HubIntro::Ready` (off during the intro cinematic).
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

/// Pressed once in the hub: start a new game instead of continuing the loaded save (the NEW GAME button).
#[derive(InputAction)]
#[action_output(bool)]
pub struct HubNewGame;

/// Input context of the loading error panel. Active while it exists: the entity is
/// spawned when a loading stage is blocked and despawned when it is resolved
/// (its actions and bindings are linked entities and despawn with it).
#[derive(Component, Debug, Default, Clone)]
pub struct LoadingInput;

/// Pressed once on the loading error panel: retry the blocked stage.
#[derive(InputAction, Debug)]
#[action_output(bool)]
pub struct LoadingConfirm;

/// Pressed once on the loading error panel: skip the blocked stage (when allowed).
#[derive(InputAction, Debug)]
#[action_output(bool)]
pub struct LoadingSkip;

/// Pressed once on the loading error panel: quit the game.
#[derive(InputAction, Debug)]
#[action_output(bool)]
pub struct LoadingBack;
