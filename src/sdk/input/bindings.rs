//! Default bindings. Bindings are entities, so they can be rebound and saved later.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::sdk::input::actions::{
    GameplayInput, HubBack, HubConfirm, HubInput, Look, MenuBack, MenuInput, Move, Pause, Sprint, Zoom,
};
use crate::sdk::schedule::GameState;

/// Gamepad look speed, chosen so a full stick deflection turns about as fast
/// as a brisk mouse flick (look intent is in "mouse pixels").
const STICK_LOOK_SCALE: f32 = 1000.0;
/// Mouse-wheel notches are coarse; one notch = several key-held frames.
const WHEEL_ZOOM_SCALE: f32 = 5.0;

/// Components that make an entity the gameplay input context. Put this on the player.
pub fn gameplay_context() -> impl Bundle {
    (
        GameplayInput,
        ContextActivity::<GameplayInput>::INACTIVE,
        ActiveInStates::<GameplayInput, GameState>::single(GameState::Playing),
    )
}

/// Spawns the gameplay actions and their default bindings on `context`.
pub fn spawn_gameplay_actions(commands: &mut Commands, context: Entity) {
    let movement = spawn_action::<GameplayInput, Move>(commands, context, "Move", ());
    // WASD as a 2D axis (same layout as the `cardinal` preset).
    bind(commands, movement, Binding::from(KeyCode::KeyD));
    bind(commands, movement, (Binding::from(KeyCode::KeyA), Negate::all()));
    bind(commands, movement, (Binding::from(KeyCode::KeyW), SwizzleAxis::YXZ));
    bind(commands, movement, (Binding::from(KeyCode::KeyS), Negate::all(), SwizzleAxis::YXZ));
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickX), DeadZone::default()));
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickY), DeadZone::default(), SwizzleAxis::YXZ));

    let look = spawn_action::<GameplayInput, Look>(commands, context, "Look", ());
    bind(commands, look, Binding::mouse_motion());
    bind(commands, look, (
        Binding::from(GamepadAxis::RightStickX),
        DeadZone::default(),
        DeltaScale::default(),
        Scale::splat(STICK_LOOK_SCALE),
    ));
    // Stick up is +1 but mouse "up" is -y, so negate after moving it to y.
    bind(commands, look, (
        Binding::from(GamepadAxis::RightStickY),
        DeadZone::default(),
        SwizzleAxis::YXZ,
        Negate::all(),
        DeltaScale::default(),
        Scale::splat(STICK_LOOK_SCALE),
    ));

    let sprint = spawn_action::<GameplayInput, Sprint>(commands, context, "Sprint", ());
    bind(commands, sprint, Binding::from(KeyCode::ShiftLeft));
    bind(commands, sprint, Binding::from(GamepadButton::LeftThumb));

    let zoom = spawn_action::<GameplayInput, Zoom>(commands, context, "Zoom", ());
    bind(commands, zoom, Binding::from(KeyCode::ArrowUp));
    bind(commands, zoom, (Binding::from(KeyCode::ArrowDown), Negate::all()));
    bind(commands, zoom, (Binding::mouse_wheel(), SwizzleAxis::YXZ, Scale::splat(WHEEL_ZOOM_SCALE)));

    let pause = spawn_action::<GameplayInput, Pause>(commands, context, "Pause", Press::default());
    bind(commands, pause, Binding::from(KeyCode::Escape));
    bind(commands, pause, Binding::from(GamepadButton::Start));
}

/// Spawns the menu actions and their default bindings on `context`.
pub fn spawn_menu_actions(commands: &mut Commands, context: Entity) {
    let back = spawn_action::<MenuInput, MenuBack>(commands, context, "Back", Press::default());
    bind(commands, back, Binding::from(KeyCode::Escape));
    bind(commands, back, Binding::from(GamepadButton::Start));
    bind(commands, back, Binding::from(GamepadButton::East));
}

/// Spawns the hub actions and their default bindings on `context`.
pub fn spawn_hub_actions(commands: &mut Commands, context: Entity) {
    let confirm = spawn_action::<HubInput, HubConfirm>(commands, context, "Ready", Press::default());
    bind(commands, confirm, Binding::from(KeyCode::Enter));
    bind(commands, confirm, Binding::from(KeyCode::Space));
    bind(commands, confirm, Binding::from(GamepadButton::South));

    let back = spawn_action::<HubInput, HubBack>(commands, context, "Cancel", Press::default());
    bind(commands, back, Binding::from(KeyCode::Escape));
    bind(commands, back, Binding::from(GamepadButton::East));
}

fn spawn_action<C: Component, A: InputAction>(
    commands: &mut Commands,
    context: Entity,
    name: &'static str,
    extra: impl Bundle,
) -> Entity {
    commands
        .spawn((ActionOf::<C>::new(context), Action::<A>::new(), Name::new(name), extra))
        .id()
}

fn bind(commands: &mut Commands, action: Entity, binding: impl Bundle) {
    commands.spawn((BindingOf(action), binding));
}

/// Short, human-readable label for a binding, for on-screen prompts.
pub fn binding_label(binding: &Binding) -> String {
    match binding {
        Binding::Keyboard { key, .. } => key_label(*key),
        Binding::MouseButton { button, .. } => format!("Mouse {button:?}"),
        Binding::MouseMotion { .. } => "Mouse".to_owned(),
        Binding::MouseWheel { .. } => "Wheel".to_owned(),
        Binding::GamepadButton(button) => format!("Pad {button:?}"),
        Binding::GamepadAxis(axis) => format!("Pad {axis:?}"),
        Binding::AnyKey => "Any key".to_owned(),
        Binding::Custom(_) | Binding::None => String::new(),
    }
}

fn key_label(key: KeyCode) -> String {
    let raw = format!("{key:?}");
    let label = raw
        .strip_prefix("Key")
        .or_else(|| raw.strip_prefix("Digit"))
        .unwrap_or(&raw);
    match label {
        "ShiftLeft" => "Left Shift".to_owned(),
        "ShiftRight" => "Right Shift".to_owned(),
        "ControlLeft" => "Left Ctrl".to_owned(),
        "ArrowUp" => "Up".to_owned(),
        "ArrowDown" => "Down".to_owned(),
        "ArrowLeft" => "Left".to_owned(),
        "ArrowRight" => "Right".to_owned(),
        "Escape" => "Esc".to_owned(),
        other => other.to_owned(),
    }
}
