//! Default bindings. Bindings are entities (`BindingOf` an action), so they can be rebound at
//! runtime (`rebind.rs`, `apply.rs`) and saved.
//!
//! Button actions (one physical button per binding) are defined once, in the [`ButtonAction`]
//! table ([`button_actions`]): stable id, label, context, required flag and default bindings. The
//! spawn functions, the default `BindingProfile` and the on-screen prompts all read that table,
//! so they cannot drift. Axis actions (move, look, zoom) carry per-binding modifiers and the title
//! moment's `AnyKey` is special: both are spawned here directly and are not rebindable yet.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

#[cfg(feature = "dev")]
use super::actions::DevFreeCam;
use super::actions::{
    Aim, Continue, Crouch, GameplayInput, HubBack, HubConfirm, HubInput, HubNewGame, Jump, LoadingBack, LoadingConfirm,
    LoadingInput, LoadingSkip, Look, MenuBack, MenuInput, Move, Pause, Recenter, Sprint, SwitchShoulder, TitleInput,
    WalkToggle, Zoom,
};
use super::apply::InputActionId;
use super::rebind::BindingProfile;
use crate::sdk::schedule::GameState;

/// Gamepad look speed, chosen so a full stick deflection turns about as fast
/// as a brisk mouse flick (look intent is in "mouse pixels").
const STICK_LOOK_SCALE: f32 = 1000.0;
/// Stick dead zones and the look stick's response exponent (`Design/Research/06_game_feel_and_input_response.md` s4:
/// move 0.15, look 0.12 + an S-curve, here `x^2`: fine aim near the centre, full speed at full deflection). Planned:
/// player settings for both (doc 06, XAG 107).
const MOVE_DEAD_ZONE: f32 = 0.15;
const LOOK_DEAD_ZONE: f32 = 0.12;
const LOOK_CURVE_EXP: f32 = 2.0;
/// Camera zoom steps per mouse-wheel notch.
const WHEEL_ZOOM_SCALE: f32 = 1.0;
/// Camera zoom steps per second while a zoom key is held.
const KEY_ZOOM_STEPS_PER_S: f32 = 5.0;

/// A keyboard key without modifiers.
const fn key(key: KeyCode) -> Binding {
    Binding::Keyboard { key, mod_keys: ModKeys::empty() }
}

/// A mouse button without modifiers.
const fn mouse(button: MouseButton) -> Binding {
    Binding::MouseButton { button, mod_keys: ModKeys::empty() }
}

/// A gamepad button.
const fn pad(button: GamepadButton) -> Binding {
    Binding::GamepadButton(button)
}

/// One rebindable button action: its stable id (profile and save key), the label shown in
/// prompts (also the action entity's `Name`), its input context and default bindings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonAction {
    /// Stable id, `<context>.<action>` (e.g. `gameplay.jump`). Never rename: saved profiles use it.
    pub id: &'static str,
    /// Prompt label and entity name, e.g. "Jump".
    pub label: &'static str,
    /// Input context name; two actions of one context may not share an input.
    pub context: &'static str,
    /// A required action must keep at least one binding.
    pub required: bool,
    /// Default bindings, keyboard / mouse first.
    pub defaults: &'static [Binding],
}

const fn button(
    id: &'static str,
    label: &'static str,
    context: &'static str,
    defaults: &'static [Binding],
) -> ButtonAction {
    ButtonAction { id, label, context, required: true, defaults }
}

pub const SPRINT: ButtonAction =
    button("gameplay.sprint", "Sprint", "gameplay", &[key(KeyCode::ShiftLeft), pad(GamepadButton::LeftThumb)]);
/// The walk toggle: keyboard only (a gamepad walks by tilting the stick less).
pub const WALK: ButtonAction = button("gameplay.walk", "Walk", "gameplay", &[key(KeyCode::AltLeft)]);
pub const JUMP: ButtonAction =
    button("gameplay.jump", "Jump", "gameplay", &[key(KeyCode::Space), pad(GamepadButton::South)]);
pub const CROUCH: ButtonAction =
    button("gameplay.crouch", "Crouch", "gameplay", &[key(KeyCode::ControlLeft), pad(GamepadButton::East)]);
pub const RECENTER: ButtonAction = button(
    "gameplay.recenter",
    "Recenter",
    "gameplay",
    &[key(KeyCode::KeyC), mouse(MouseButton::Middle), pad(GamepadButton::RightThumb)],
);
pub const SHOULDER: ButtonAction =
    button("gameplay.shoulder", "Shoulder", "gameplay", &[key(KeyCode::KeyV), pad(GamepadButton::DPadRight)]);
pub const AIM: ButtonAction =
    button("gameplay.aim", "Aim", "gameplay", &[mouse(MouseButton::Right), pad(GamepadButton::LeftTrigger2)]);
pub const PAUSE: ButtonAction =
    button("gameplay.pause", "Pause", "gameplay", &[key(KeyCode::Escape), pad(GamepadButton::Start)]);
/// `--features dev`: the free camera toggle (not required).
#[cfg(feature = "dev")]
pub const FREE_CAM: ButtonAction = ButtonAction {
    id: "gameplay.free_camera",
    label: "Free camera",
    context: "gameplay",
    required: false,
    defaults: &[key(KeyCode::F4)],
};
pub const MENU_BACK: ButtonAction =
    button("menu.back", "Back", "menu", &[key(KeyCode::Escape), pad(GamepadButton::Start), pad(GamepadButton::East)]);
pub const HUB_READY: ButtonAction =
    button("hub.ready", "Ready", "hub", &[key(KeyCode::Enter), key(KeyCode::Space), pad(GamepadButton::South)]);
pub const HUB_CANCEL: ButtonAction =
    button("hub.cancel", "Cancel", "hub", &[key(KeyCode::Escape), pad(GamepadButton::East)]);
pub const HUB_NEW_GAME: ButtonAction =
    button("hub.new_game", "New game", "hub", &[key(KeyCode::KeyN), pad(GamepadButton::West)]);
pub const LOADING_RETRY: ButtonAction =
    button("loading.retry", "Retry", "loading", &[key(KeyCode::Enter), pad(GamepadButton::South)]);
pub const LOADING_SKIP: ButtonAction =
    button("loading.skip", "Skip", "loading", &[key(KeyCode::KeyS), pad(GamepadButton::West)]);
pub const LOADING_QUIT: ButtonAction =
    button("loading.quit", "Quit", "loading", &[key(KeyCode::Escape), pad(GamepadButton::East)]);

/// Every rebindable button action.
const BUTTON_ACTIONS: &[ButtonAction] = &[
    SPRINT,
    WALK,
    JUMP,
    CROUCH,
    RECENTER,
    SHOULDER,
    AIM,
    PAUSE,
    #[cfg(feature = "dev")]
    FREE_CAM,
    MENU_BACK,
    HUB_READY,
    HUB_CANCEL,
    HUB_NEW_GAME,
    LOADING_RETRY,
    LOADING_SKIP,
    LOADING_QUIT,
];

/// Every rebindable button action (the dev free camera only with `--features dev`).
pub fn button_actions() -> &'static [ButtonAction] {
    BUTTON_ACTIONS
}

/// Ids of actions that exist only with `--features dev` (a saved profile may name them in any build).
pub const DEV_ONLY_ACTION_IDS: [&str; 1] = ["gameplay.free_camera"];

/// Inputs held by the non-rebindable actions of `context`, as `(input, action id)`: a button action
/// of that context may not take them (e.g. W moves, so Jump cannot be W).
pub fn reserved_inputs(context: &str) -> Vec<(Binding, &'static str)> {
    match context {
        "gameplay" => MOVE_KEYS
            .into_iter()
            .map(|key| (Binding::from(key), MOVE.0))
            .chain([ZOOM_IN_KEY, ZOOM_OUT_KEY].into_iter().map(|key| (Binding::from(key), ZOOM.0)))
            .collect(),
        _ => Vec::new(),
    }
}

// Axis actions: ids and labels (spawned directly: their bindings carry modifiers).
const MOVE: (&str, &str) = ("gameplay.move", "Move");
const LOOK: (&str, &str) = ("gameplay.look", "Look");
const ZOOM: (&str, &str) = ("gameplay.zoom", "Zoom");
const TITLE_CONTINUE: (&str, &str) = ("title.continue", "Continue");
/// Movement keys in prompt order: forward, left, back, right.
const MOVE_KEYS: [KeyCode; 4] = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
const ZOOM_IN_KEY: KeyCode = KeyCode::ArrowUp;
const ZOOM_OUT_KEY: KeyCode = KeyCode::ArrowDown;

/// Components that make an entity the gameplay input context. Put this on the player.
pub fn gameplay_context() -> impl Bundle {
    (
        GameplayInput,
        ContextActivity::<GameplayInput>::INACTIVE,
        ActiveInStates::<GameplayInput, GameState>::single(GameState::Playing),
    )
}

/// Spawns the gameplay actions and their default bindings on `context`. When the active
/// `BindingProfile` differs from the defaults, `apply.rs` swaps the bindings in on the next frame.
pub fn spawn_gameplay_actions(commands: &mut Commands, context: Entity) {
    let movement = spawn_plain::<GameplayInput, Move>(commands, context, MOVE);
    // WASD as a 2D axis (same layout as the `cardinal` preset).
    // Spawned in prompt order (W A S D), so the live HUD hint reads like the loading prompts.
    let [forward, left, back, right] = MOVE_KEYS;
    bind(commands, movement, (Binding::from(forward), SwizzleAxis::YXZ));
    bind(commands, movement, (Binding::from(left), Negate::all()));
    bind(commands, movement, (Binding::from(back), Negate::all(), SwizzleAxis::YXZ));
    bind(commands, movement, Binding::from(right));
    let move_dead = DeadZone { lower_threshold: MOVE_DEAD_ZONE, ..DeadZone::default() };
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickX), move_dead));
    bind(commands, movement, (Binding::from(GamepadAxis::LeftStickY), move_dead, SwizzleAxis::YXZ));
    let look_dead = DeadZone { lower_threshold: LOOK_DEAD_ZONE, ..DeadZone::default() };

    let look = spawn_plain::<GameplayInput, Look>(commands, context, LOOK);
    bind(commands, look, Binding::mouse_motion());
    bind(
        commands,
        look,
        (
            Binding::from(GamepadAxis::RightStickX),
            look_dead,
            ExponentialCurve::splat(LOOK_CURVE_EXP),
            DeltaScale::default(),
            Scale::splat(STICK_LOOK_SCALE),
        ),
    );
    // Stick up is +1 but mouse "up" is -y, so negate after moving it to y.
    bind(
        commands,
        look,
        (
            Binding::from(GamepadAxis::RightStickY),
            look_dead,
            ExponentialCurve::splat(LOOK_CURVE_EXP),
            SwizzleAxis::YXZ,
            Negate::all(),
            DeltaScale::default(),
            Scale::splat(STICK_LOOK_SCALE),
        ),
    );

    spawn_button::<GameplayInput, Sprint>(commands, context, &SPRINT, ());
    spawn_button::<GameplayInput, WalkToggle>(commands, context, &WALK, Press::default());
    spawn_button::<GameplayInput, Jump>(commands, context, &JUMP, ());
    spawn_button::<GameplayInput, Crouch>(commands, context, &CROUCH, ());

    let zoom = spawn_plain::<GameplayInput, Zoom>(commands, context, ZOOM);
    bind(commands, zoom, (Binding::from(ZOOM_IN_KEY), DeltaScale::default(), Scale::splat(KEY_ZOOM_STEPS_PER_S)));
    bind(
        commands,
        zoom,
        (Binding::from(ZOOM_OUT_KEY), Negate::all(), DeltaScale::default(), Scale::splat(KEY_ZOOM_STEPS_PER_S)),
    );
    bind(commands, zoom, (Binding::mouse_wheel(), SwizzleAxis::YXZ, Scale::splat(WHEEL_ZOOM_SCALE)));

    spawn_button::<GameplayInput, Recenter>(commands, context, &RECENTER, Press::default());
    spawn_button::<GameplayInput, SwitchShoulder>(commands, context, &SHOULDER, Press::default());
    spawn_button::<GameplayInput, Aim>(commands, context, &AIM, ());
    #[cfg(feature = "dev")]
    spawn_button::<GameplayInput, DevFreeCam>(commands, context, &FREE_CAM, Press::default());
    spawn_button::<GameplayInput, Pause>(commands, context, &PAUSE, Press::default());
}

/// Spawns the menu actions and their default bindings on `context`.
pub fn spawn_menu_actions(commands: &mut Commands, context: Entity) {
    spawn_button::<MenuInput, MenuBack>(commands, context, &MENU_BACK, Press::default());
}

/// Spawns the hub actions and their default bindings on `context`.
pub fn spawn_hub_actions(commands: &mut Commands, context: Entity) {
    spawn_button::<HubInput, HubConfirm>(commands, context, &HUB_READY, Press::default());
    spawn_button::<HubInput, HubBack>(commands, context, &HUB_CANCEL, Press::default());
    spawn_button::<HubInput, HubNewGame>(commands, context, &HUB_NEW_GAME, Press::default());
}

/// Spawns the title moment action on `context` (a `TitleInput` entity): any key, mouse button
/// or gamepad button continues (`Binding::AnyKey`, pressed once).
pub fn spawn_title_actions(commands: &mut Commands, context: Entity) {
    let continue_action = spawn_plain::<TitleInput, Continue>(commands, context, TITLE_CONTINUE);
    commands.entity(continue_action).insert(Press::default());
    bind(commands, continue_action, Binding::AnyKey);
}

/// Spawns the loading error panel actions and their default bindings on `context`
/// (a `LoadingInput` entity): Enter / pad South = retry, S / pad West = skip,
/// Esc / pad East = quit.
pub fn spawn_loading_actions(commands: &mut Commands, context: Entity) {
    spawn_button::<LoadingInput, LoadingConfirm>(commands, context, &LOADING_RETRY, Press::default());
    spawn_button::<LoadingInput, LoadingSkip>(commands, context, &LOADING_SKIP, Press::default());
    spawn_button::<LoadingInput, LoadingBack>(commands, context, &LOADING_QUIT, Press::default());
}

/// Keyboard / mouse labels of `bindings`, space-separated ("" when there is none).
fn keyboard_mouse_labels(bindings: &[Binding]) -> String {
    bindings
        .iter()
        .filter(|binding| {
            matches!(
                binding,
                Binding::Keyboard { .. }
                    | Binding::MouseButton { .. }
                    | Binding::MouseMotion { .. }
                    | Binding::MouseWheel { .. }
            )
        })
        .map(binding_label)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Keyboard prompts of the loading error panel from `profile`, as `(action, keys)` in the order
/// Retry, Skip, Quit, e.g. `("Retry", "Enter")`.
pub fn loading_prompts_for(profile: &BindingProfile) -> Vec<(&'static str, String)> {
    [LOADING_RETRY, LOADING_SKIP, LOADING_QUIT]
        .into_iter()
        .map(|action| (action.label, keyboard_mouse_labels(&profile.bindings(action.id))))
        .collect()
}

/// Keyboard / mouse prompts of the gameplay actions from `profile`, in display order, as
/// `(action, keys)`, e.g. `("Move", "W A S D")`. For screens shown before the player (and its
/// binding entities) exists, such as "Entering the world". Actions without a keyboard / mouse
/// binding are left out.
pub fn gameplay_prompts(profile: &BindingProfile) -> Vec<(&'static str, String)> {
    let buttons = |action: &ButtonAction| (action.label, keyboard_mouse_labels(&profile.bindings(action.id)));
    let move_keys: Vec<Binding> = MOVE_KEYS.into_iter().map(Binding::from).collect();
    let mut prompts = vec![
        (MOVE.1, keyboard_mouse_labels(&move_keys)),
        (LOOK.1, keyboard_mouse_labels(&[Binding::mouse_motion()])),
        buttons(&SPRINT),
        buttons(&WALK),
        buttons(&JUMP),
        buttons(&CROUCH),
        (ZOOM.1, keyboard_mouse_labels(&[Binding::mouse_wheel()])),
        buttons(&RECENTER),
        buttons(&SHOULDER),
        buttons(&AIM),
        buttons(&PAUSE),
    ];
    #[cfg(feature = "dev")]
    prompts.push(buttons(&FREE_CAM));
    prompts.retain(|(_, keys)| !keys.is_empty());
    prompts
}

/// An action entity on `context` with its id and label and no bindings (axis actions and the
/// title moment bind their inputs with modifiers or `AnyKey` afterwards).
fn spawn_plain<C: Component, A: InputAction>(
    commands: &mut Commands,
    context: Entity,
    (id, label): (&'static str, &'static str),
) -> Entity {
    commands.spawn((ActionOf::<C>::new(context), Action::<A>::new(), Name::new(label), InputActionId(id))).id()
}

/// A button action entity on `context` with its default bindings.
fn spawn_button<C: Component, A: InputAction>(
    commands: &mut Commands,
    context: Entity,
    action: &ButtonAction,
    extra: impl Bundle,
) -> Entity {
    let entity = commands
        .spawn((
            ActionOf::<C>::new(context),
            Action::<A>::new(),
            Name::new(action.label),
            InputActionId(action.id),
            extra,
        ))
        .id();
    for binding in action.defaults {
        bind(commands, entity, *binding);
    }
    entity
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
    let label = raw.strip_prefix("Key").or_else(|| raw.strip_prefix("Digit")).unwrap_or(&raw);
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

    /// Spawns `spawn` on a fresh context entity and returns `(action label, id, bindings)` per action.
    fn spawned(spawn: fn(&mut Commands, Entity), context: impl Bundle) -> Vec<(String, &'static str, Vec<Binding>)> {
        let mut world = World::new();
        let context = world.spawn(context).id();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        spawn(&mut commands, context);
        queue.apply(&mut world);
        let mut actions = world.query::<(Entity, &Name, &InputActionId)>();
        let mut bindings = world.query::<(&BindingOf, &Binding)>();
        let mut out = Vec::new();
        for (entity, name, id) in actions.iter(&world) {
            let bound: Vec<Binding> =
                bindings.iter(&world).filter(|(of, _)| of.0 == entity).map(|(_, binding)| *binding).collect();
            out.push((name.as_str().to_owned(), id.0, bound));
        }
        out
    }

    fn all_spawned() -> Vec<(String, &'static str, Vec<Binding>)> {
        let mut all = spawned(spawn_gameplay_actions, GameplayInput);
        all.extend(spawned(spawn_menu_actions, MenuInput));
        all.extend(spawned(spawn_hub_actions, HubInput));
        all.extend(spawned(spawn_loading_actions, LoadingInput));
        all.extend(spawned(spawn_title_actions, TitleInput));
        all
    }

    #[test]
    fn default_profile_equals_the_spawned_bindings() {
        let profile = BindingProfile::default();
        let spawned = all_spawned();
        for action in button_actions() {
            let matching: Vec<_> = spawned.iter().filter(|(_, id, _)| *id == action.id).collect();
            assert_eq!(matching.len(), 1, "{} is spawned exactly once", action.id);
            assert_eq!(matching[0].0, action.label, "entity name is the label");
            assert_eq!(matching[0].2, profile.bindings(action.id), "{}: spawned = default profile", action.id);
        }
        let ids: HashSet<&str> = spawned.iter().map(|(_, id, _)| *id).collect();
        assert_eq!(ids.len(), spawned.len(), "action ids are unique");
        for id in &ids {
            let (context, name) = id.split_once('.').expect("<context>.<action>");
            assert!(
                !context.is_empty()
                    && !name.is_empty()
                    && id.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_'),
                "{id}"
            );
        }
    }

    #[test]
    fn default_gameplay_prompts_match_spawned_bindings() {
        // Keyboard/mouse labels per action label, from the spawned binding entities.
        let mut bound: HashMap<String, HashSet<String>> = HashMap::new();
        for (label, _, bindings) in spawned(spawn_gameplay_actions, GameplayInput) {
            for binding in bindings {
                bound.entry(label.clone()).or_default().insert(binding_label(&binding));
            }
        }
        let prompts = gameplay_prompts(&BindingProfile::default());
        for (action, keys) in &prompts {
            let labels = bound.get(*action).unwrap_or_else(|| panic!("{action} is prompted but not spawned"));
            // Every shown label is one of the action's bound inputs (labels may hold spaces:
            // "Left Shift", "Mouse Middle"), and together they make up the whole prompt.
            let mut rest = keys.clone();
            for label in labels.iter().filter(|label| keys.contains(label.as_str())) {
                rest = rest.replacen(label.as_str(), "", 1);
            }
            assert!(rest.trim().is_empty(), "{action}: {keys:?} shows {rest:?}, which is not bound");
        }
        assert_eq!(prompts.first(), Some(&("Move", "W A S D".to_owned())));
        assert!(prompts.contains(&("Sprint", "Left Shift".to_owned())));
        assert!(prompts.contains(&("Jump", "Space".to_owned())));
        assert!(prompts.contains(&("Pause", "Esc".to_owned())));
        assert!(prompts.contains(&("Aim", "Mouse Right".to_owned())));
        assert!(prompts.contains(&("Recenter", "C Mouse Middle".to_owned())));
        assert!(prompts.contains(&("Shoulder", "V".to_owned())));
        assert!(prompts.contains(&("Zoom", "Wheel".to_owned())));
        assert!(
            prompts.iter().all(|(action, keys)| !keys.is_empty()
                && (action.chars().chain(keys.chars())).all(|c| c.is_ascii_graphic() || c == ' ')),
            "prompts are non-empty printable ASCII: {prompts:?}"
        );
    }

    #[test]
    fn prompts_follow_a_rebound_profile() {
        use crate::sdk::input::rebind::{DeviceKind, RebindChange};
        let profile = BindingProfile::default()
            .rebind("gameplay.jump", RebindChange::Bind(key(KeyCode::KeyF)))
            .and_then(|p| p.rebind("loading.retry", RebindChange::Bind(key(KeyCode::KeyR))))
            .and_then(|p| p.rebind("gameplay.crouch", RebindChange::Clear(DeviceKind::KeyboardMouse)))
            .expect("valid rebinds");
        let prompts = gameplay_prompts(&profile);
        assert!(prompts.contains(&("Jump", "F".to_owned())));
        assert!(!prompts.iter().any(|(action, _)| *action == "Crouch"), "no keyboard binding: no prompt");
        assert_eq!(loading_prompts_for(&profile).first(), Some(&("Retry", "R".to_owned())));
    }

    #[test]
    fn title_action_takes_any_key() {
        let spawned = spawned(spawn_title_actions, TitleInput);
        assert_eq!(spawned, [("Continue".to_owned(), "title.continue", vec![Binding::AnyKey])]);
    }

    #[test]
    fn loading_prompts_match_spawned_bindings() {
        let prompts = loading_prompts_for(&BindingProfile::default());
        assert_eq!(prompts, [("Retry", "Enter".to_owned()), ("Skip", "S".to_owned()), ("Quit", "Esc".to_owned())]);
        let spawned = spawned(spawn_loading_actions, LoadingInput);
        for (action, key) in prompts {
            let (_, _, bindings) = spawned.iter().find(|(label, _, _)| label == action).expect("spawned");
            assert!(
                bindings.iter().any(|binding| binding_label(binding) == key),
                "{action}: {key} is shown but not bound"
            );
        }
    }
}
