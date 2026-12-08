//! Default bindings. Bindings are entities, so they can be rebound and saved later.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

#[cfg(feature = "dev")]
use crate::sdk::input::actions::DevFreeCam;
use crate::sdk::input::actions::{
    Aim, Continue, Crouch, GameplayInput, HubBack, HubConfirm, HubInput, LoadingBack, LoadingConfirm, LoadingInput, LoadingSkip,
    Jump, Look, MenuBack, MenuInput, Move, Pause, Recenter, Sprint, SwitchShoulder, TitleInput, Zoom,
};
use crate::sdk::schedule::GameState;

/// Gamepad look speed, chosen so a full stick deflection turns about as fast
/// as a brisk mouse flick (look intent is in "mouse pixels").
const STICK_LOOK_SCALE: f32 = 1000.0;
/// Camera zoom steps per mouse-wheel notch.
const WHEEL_ZOOM_SCALE: f32 = 1.0;
/// Camera zoom steps per second while a zoom key is held.
const KEY_ZOOM_STEPS_PER_S: f32 = 5.0;

// Gameplay action names (entity `Name`s and on-screen prompt labels) and their default
// keyboard keys. `spawn_gameplay_actions` and `default_gameplay_prompts` both read
// these, so the prompts shown before the player exists cannot drift from the bindings.
const MOVE: &str = "Move";
const LOOK: &str = "Look";
const SPRINT: &str = "Sprint";
const JUMP: &str = "Jump";
const CROUCH: &str = "Crouch";
const ZOOM: &str = "Zoom";
const PAUSE: &str = "Pause";
const RECENTER: &str = "Recenter";
const SHOULDER: &str = "Shoulder";
const AIM: &str = "Aim";
#[cfg(feature = "dev")]
const FREE_CAM: &str = "Free camera";
/// Movement keys in prompt order: forward, left, back, right.
const MOVE_KEYS: [KeyCode; 4] = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
const SPRINT_KEY: KeyCode = KeyCode::ShiftLeft;
const JUMP_KEY: KeyCode = KeyCode::Space;
const CROUCH_KEY: KeyCode = KeyCode::ControlLeft;
const ZOOM_IN_KEY: KeyCode = KeyCode::ArrowUp;
const ZOOM_OUT_KEY: KeyCode = KeyCode::ArrowDown;
const PAUSE_KEY: KeyCode = KeyCode::Escape;
const RECENTER_KEY: KeyCode = KeyCode::KeyC;
const RECENTER_MOUSE: MouseButton = MouseButton::Middle;
const SHOULDER_KEY: KeyCode = KeyCode::KeyV;
const AIM_MOUSE: MouseButton = MouseButton::Right;
#[cfg(feature = "dev")]
const FREE_CAM_KEY: KeyCode = KeyCode::F4;

// Loading error panel actions (shared by `spawn_loading_actions` and `loading_prompts`).
const RETRY: &str = "Retry";
const SKIP: &str = "Skip";
const QUIT: &str = "Quit";
const RETRY_KEY: KeyCode = KeyCode::Enter;
const SKIP_KEY: KeyCode = KeyCode::KeyS;
const QUIT_KEY: KeyCode = KeyCode::Escape;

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
    let movement = spawn_action::<GameplayInput, Move>(commands, context, MOVE, ());
    // WASD as a 2D axis (same layout as the `cardinal` preset).
    let [forward, left, back, right] = MOVE_KEYS;
    bind(commands, movement, Binding::from(right));
    bind(commands, movement, (Binding::from(left), Negate::all()));
    bind(commands, movement, (Binding::from(forward), SwizzleAxis::YXZ));
    bind(commands, movement, (Binding::from(back), Negate::all(), SwizzleAxis::YXZ));
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickX), DeadZone::default()));
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickY), DeadZone::default(), SwizzleAxis::YXZ));

    let look = spawn_action::<GameplayInput, Look>(commands, context, LOOK, ());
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

    let sprint = spawn_action::<GameplayInput, Sprint>(commands, context, SPRINT, ());
    bind(commands, sprint, Binding::from(SPRINT_KEY));
    bind(commands, sprint, Binding::from(GamepadButton::LeftThumb));

    let jump = spawn_action::<GameplayInput, Jump>(commands, context, JUMP, ());
    bind(commands, jump, Binding::from(JUMP_KEY));
    bind(commands, jump, Binding::from(GamepadButton::South));

    let crouch = spawn_action::<GameplayInput, Crouch>(commands, context, CROUCH, ());
    bind(commands, crouch, Binding::from(CROUCH_KEY));
    bind(commands, crouch, Binding::from(GamepadButton::East));

    let zoom = spawn_action::<GameplayInput, Zoom>(commands, context, ZOOM, ());
    bind(commands, zoom, (Binding::from(ZOOM_IN_KEY), DeltaScale::default(), Scale::splat(KEY_ZOOM_STEPS_PER_S)));
    bind(commands, zoom, (Binding::from(ZOOM_OUT_KEY), Negate::all(), DeltaScale::default(), Scale::splat(KEY_ZOOM_STEPS_PER_S)));
    bind(commands, zoom, (Binding::mouse_wheel(), SwizzleAxis::YXZ, Scale::splat(WHEEL_ZOOM_SCALE)));

    let recenter = spawn_action::<GameplayInput, Recenter>(commands, context, RECENTER, Press::default());
    bind(commands, recenter, Binding::from(RECENTER_KEY));
    bind(commands, recenter, Binding::from(RECENTER_MOUSE));
    bind(commands, recenter, Binding::from(GamepadButton::RightThumb));

    let shoulder = spawn_action::<GameplayInput, SwitchShoulder>(commands, context, SHOULDER, Press::default());
    bind(commands, shoulder, Binding::from(SHOULDER_KEY));
    bind(commands, shoulder, Binding::from(GamepadButton::DPadRight));

    let aim = spawn_action::<GameplayInput, Aim>(commands, context, AIM, ());
    bind(commands, aim, Binding::from(AIM_MOUSE));
    bind(commands, aim, Binding::from(GamepadButton::LeftTrigger2));

    #[cfg(feature = "dev")]
    {
        let free = spawn_action::<GameplayInput, DevFreeCam>(commands, context, FREE_CAM, Press::default());
        bind(commands, free, Binding::from(FREE_CAM_KEY));
    }

    let pause = spawn_action::<GameplayInput, Pause>(commands, context, PAUSE, Press::default());
    bind(commands, pause, Binding::from(PAUSE_KEY));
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

/// Spawns the title moment action on `context` (a `TitleInput` entity): any key, mouse button
/// or gamepad button continues (`Binding::AnyKey`, pressed once).
pub fn spawn_title_actions(commands: &mut Commands, context: Entity) {
    let continue_action = spawn_action::<TitleInput, Continue>(commands, context, "Continue", Press::default());
    bind(commands, continue_action, Binding::AnyKey);
}

/// Spawns the loading error panel actions and their default bindings on `context`
/// (a `LoadingInput` entity): Enter / pad South = retry, S / pad West = skip,
/// Esc / pad East = quit.
pub fn spawn_loading_actions(commands: &mut Commands, context: Entity) {
    let retry = spawn_action::<LoadingInput, LoadingConfirm>(commands, context, RETRY, Press::default());
    bind(commands, retry, Binding::from(RETRY_KEY));
    bind(commands, retry, Binding::from(GamepadButton::South));

    let skip = spawn_action::<LoadingInput, LoadingSkip>(commands, context, SKIP, Press::default());
    bind(commands, skip, Binding::from(SKIP_KEY));
    bind(commands, skip, Binding::from(GamepadButton::West));

    let back = spawn_action::<LoadingInput, LoadingBack>(commands, context, QUIT, Press::default());
    bind(commands, back, Binding::from(QUIT_KEY));
    bind(commands, back, Binding::from(GamepadButton::East));
}

/// Keyboard prompts of the loading error panel as `(action, key)`, in the order
/// Retry, Skip, Quit, e.g. `("Retry", "Enter")`. Same constants as
/// `spawn_loading_actions`, so the hint cannot drift from the bindings.
pub fn loading_prompts() -> Vec<(&'static str, String)> {
    [(RETRY, RETRY_KEY), (SKIP, SKIP_KEY), (QUIT, QUIT_KEY)]
        .into_iter()
        .map(|(action, key)| (action, binding_label(&Binding::from(key))))
        .collect()
}

/// Keyboard/mouse prompts of the default gameplay bindings, in display order, as
/// `(action, keys)`, e.g. `("Move", "W A S D")`. For screens shown before the player
/// (and its binding entities) exists, such as "Entering the world".
/// Built from the same constants as `spawn_gameplay_actions`; a unit test checks
/// every shown key is really bound. After rebinding exists, read saved bindings instead.
pub fn default_gameplay_prompts() -> Vec<(&'static str, String)> {
    gameplay_prompt_bindings()
        .into_iter()
        .map(|(action, bindings)| {
            let keys: Vec<String> = bindings.iter().map(binding_label).collect();
            (action, keys.join(" "))
        })
        .collect()
}

/// The keyboard/mouse bindings each gameplay prompt shows.
fn gameplay_prompt_bindings() -> Vec<(&'static str, Vec<Binding>)> {
    let prompts = vec![
        (MOVE, MOVE_KEYS.into_iter().map(Binding::from).collect()),
        (LOOK, vec![Binding::mouse_motion()]),
        (SPRINT, vec![Binding::from(SPRINT_KEY)]),
        (JUMP, vec![Binding::from(JUMP_KEY)]),
        (CROUCH, vec![Binding::from(CROUCH_KEY)]),
        (ZOOM, vec![Binding::mouse_wheel()]),
        (RECENTER, vec![Binding::from(RECENTER_KEY), Binding::from(RECENTER_MOUSE)]),
        (SHOULDER, vec![Binding::from(SHOULDER_KEY)]),
        (AIM, vec![Binding::from(AIM_MOUSE)]),
        (PAUSE, vec![Binding::from(PAUSE_KEY)]),
    ];
    #[cfg(feature = "dev")]
    let prompts = {
        let mut prompts = prompts;
        prompts.push((FREE_CAM, vec![Binding::from(FREE_CAM_KEY)]));
        prompts
    };
    prompts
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

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy::ecs::world::CommandQueue;

    use super::*;

    fn is_keyboard_or_mouse(binding: &Binding) -> bool {
        matches!(
            binding,
            Binding::Keyboard { .. } | Binding::MouseButton { .. } | Binding::MouseMotion { .. } | Binding::MouseWheel { .. }
        )
    }

    #[test]
    fn default_gameplay_prompts_match_spawned_bindings() {
        let mut world = World::new();
        let context = world.spawn(GameplayInput).id();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        spawn_gameplay_actions(&mut commands, context);
        queue.apply(&mut world);

        // Keyboard/mouse labels per action name, from the spawned binding entities.
        let mut spawned: HashMap<String, HashSet<String>> = HashMap::new();
        let mut bindings = world.query::<(&BindingOf, &Binding)>();
        for (binding_of, binding) in bindings.iter(&world) {
            if !is_keyboard_or_mouse(binding) {
                continue;
            }
            let action = world.get::<Name>(binding_of.0).expect("action entity has a Name");
            spawned.entry(action.as_str().to_owned()).or_default().insert(binding_label(binding));
        }

        let prompted: HashSet<&str> = gameplay_prompt_bindings().iter().map(|(action, _)| *action).collect();
        let bound: HashSet<&str> = spawned.keys().map(String::as_str).collect();
        assert_eq!(prompted, bound, "every keyboard/mouse action has exactly one prompt");

        for (action, shown) in gameplay_prompt_bindings() {
            let labels = &spawned[action];
            for binding in &shown {
                assert!(labels.contains(&binding_label(binding)), "{action}: {binding:?} is shown but not bound");
            }
        }

        let prompts = default_gameplay_prompts();
        assert_eq!(prompts.first(), Some(&("Move", "W A S D".to_owned())));
        assert!(prompts.contains(&("Sprint", "Left Shift".to_owned())));
        assert!(prompts.contains(&("Pause", "Esc".to_owned())));
        assert!(prompts.contains(&("Aim", "Mouse Right".to_owned())));
        assert!(prompts.contains(&("Recenter", "C Mouse Middle".to_owned())));
        assert!(prompts.contains(&("Shoulder", "V".to_owned())));
        assert!(
            prompts.iter().all(|(action, keys)| !keys.is_empty() && (action.chars().chain(keys.chars())).all(|c| c.is_ascii_graphic() || c == ' ')),
            "prompts are non-empty printable ASCII: {prompts:?}"
        );
    }

    #[test]
    fn title_action_takes_any_key() {
        let mut world = World::new();
        let context = world.spawn(TitleInput).id();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        spawn_title_actions(&mut commands, context);
        queue.apply(&mut world);

        let mut bindings = world.query::<(&BindingOf, &Binding)>();
        let bound: Vec<(String, Binding)> = bindings
            .iter(&world)
            .map(|(binding_of, binding)| {
                let action = world.get::<Name>(binding_of.0).expect("action entity has a Name");
                (action.as_str().to_owned(), *binding)
            })
            .collect();
        assert_eq!(bound, [("Continue".to_owned(), Binding::AnyKey)]);
    }

    #[test]
    fn loading_prompts_match_spawned_bindings() {
        let mut world = World::new();
        let context = world.spawn(LoadingInput).id();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        spawn_loading_actions(&mut commands, context);
        queue.apply(&mut world);

        let mut bound: HashSet<(String, String)> = HashSet::new();
        let mut bindings = world.query::<(&BindingOf, &Binding)>();
        for (binding_of, binding) in bindings.iter(&world) {
            let action = world.get::<Name>(binding_of.0).expect("action entity has a Name");
            bound.insert((action.as_str().to_owned(), binding_label(binding)));
        }
        let prompts = loading_prompts();
        assert_eq!(
            prompts,
            [("Retry", "Enter".to_owned()), ("Skip", "S".to_owned()), ("Quit", "Esc".to_owned())]
        );
        for (action, key) in prompts {
            assert!(bound.contains(&(action.to_owned(), key.clone())), "{action}: {key} is shown but not bound");
        }
    }
}
