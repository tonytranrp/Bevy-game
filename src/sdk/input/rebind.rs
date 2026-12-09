//! Runtime rebinding (contract C7): the serialisable [`BindingProfile`] (action id -> bindings),
//! its validation, and the pure rebind rule. Applying a profile to the binding entities is in
//! `apply.rs`; the `RebindRequested` order handler is in `logic/input` (sdk cannot read events).
//!
//! Scope: button actions (one physical button per binding, no modifiers): sprint, jump, crouch,
//! recenter, shoulder, aim, pause, the menu / hub / loading buttons. Axis actions (move, look,
//! zoom) carry per-binding modifiers (negate, swizzle, scale) and the title moment uses `AnyKey`:
//! they are not rebindable yet ([`RebindRefusal::NotRebindable`]), and a button action may not take
//! an input they use in the same context (`bindings::reserved_inputs`).
//!
//! Binding text of a request: `key:<KeyCode>` (`key:KeyF`), `mouse:<MouseButton>` (`mouse:Right`),
//! `pad:<GamepadButton>` (`pad:South`), or `clear:keyboard_mouse` / `clear:gamepad` (remove that
//! device's bindings). A new binding replaces the action's bindings of the same device kind.

use std::collections::BTreeMap;
use std::fmt;

use bevy_enhanced_input::prelude::{Binding, ModKeys};
use serde::{Deserialize, Serialize};

use super::bindings::{ButtonAction, DEV_ONLY_ACTION_IDS, button_actions, reserved_inputs};

/// Schema version of a saved [`BindingProfile`].
pub const PROFILE_VERSION: u32 = 1;

/// Device kind of a binding: a rebind replaces bindings of one kind only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    KeyboardMouse,
    Gamepad,
    /// `AnyKey`: any device (the title moment).
    Any,
}

/// The device kind of `binding`.
pub fn device_kind(binding: &Binding) -> DeviceKind {
    match binding {
        Binding::GamepadButton(_) | Binding::GamepadAxis(_) => DeviceKind::Gamepad,
        Binding::AnyKey | Binding::Custom(_) | Binding::None => DeviceKind::Any,
        Binding::Keyboard { .. }
        | Binding::MouseButton { .. }
        | Binding::MouseMotion { .. }
        | Binding::MouseWheel { .. } => DeviceKind::KeyboardMouse,
    }
}

/// Bindings of every rebindable action, by stable action id (`gameplay.jump`, `menu.back`, ...).
/// Saved in the settings file as the `input_bindings` section (`settings.rs`, contract C5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, bevy::prelude::Resource)]
pub struct BindingProfile {
    /// Schema version ([`PROFILE_VERSION`]).
    pub version: u32,
    /// Action id -> its bindings (button bindings only).
    pub actions: BTreeMap<String, Vec<Binding>>,
}

impl Default for BindingProfile {
    /// The game's default bindings (the same table `spawn_*_actions` spawns).
    fn default() -> Self {
        let actions = button_actions().iter().map(|action| (action.id.to_owned(), action.defaults.to_vec())).collect();
        Self { version: PROFILE_VERSION, actions }
    }
}

/// Why a rebind or a profile was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebindRefusal {
    /// No action has this id.
    UnknownAction(String),
    /// The action exists but is an axis action (bindings with modifiers).
    NotRebindable(String),
    /// The binding text does not parse (see the module docs for the grammar).
    BadBinding(String),
    /// The same input is already bound to `other` in the same input context.
    Conflict { action: String, other: String },
    /// The change would leave a required action without any binding.
    LastBinding(String),
    /// A profile names an action twice, has the wrong version or a non-button binding.
    BadProfile(String),
}

impl fmt::Display for RebindRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction(id) => write!(f, "unknown action {id:?}"),
            Self::NotRebindable(id) => write!(f, "action {id:?} cannot be rebound yet"),
            Self::BadBinding(text) => write!(f, "cannot read binding {text:?}"),
            Self::Conflict { action, other } => write!(f, "{action:?}: that input is already used by {other:?}"),
            Self::LastBinding(id) => write!(f, "{id:?} needs at least one binding"),
            Self::BadProfile(why) => write!(f, "invalid binding profile: {why}"),
        }
    }
}

/// What a request does to an action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RebindChange {
    /// Bind this input (replacing the action's bindings of the same device kind).
    Bind(Binding),
    /// Remove every binding of this device kind.
    Clear(DeviceKind),
}

/// Parses request text: `key:KeyF`, `mouse:Right`, `pad:South`, `clear:keyboard_mouse`,
/// `clear:gamepad`. Case-sensitive Bevy names after the colon.
pub fn parse_change(text: &str) -> Result<RebindChange, RebindRefusal> {
    let bad = || RebindRefusal::BadBinding(text.to_owned());
    let (kind, value) = text.trim().split_once(':').ok_or_else(bad)?;
    let value = value.trim();
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(bad());
    }
    let mod_keys = ModKeys::empty();
    match kind.trim() {
        "key" => {
            ron::from_str(value).map(|key| RebindChange::Bind(Binding::Keyboard { key, mod_keys })).map_err(|_| bad())
        }
        "mouse" => ron::from_str(value)
            .map(|button| RebindChange::Bind(Binding::MouseButton { button, mod_keys }))
            .map_err(|_| bad()),
        "pad" => {
            ron::from_str(value).map(|button| RebindChange::Bind(Binding::GamepadButton(button))).map_err(|_| bad())
        }
        "clear" => match value {
            "keyboard_mouse" => Ok(RebindChange::Clear(DeviceKind::KeyboardMouse)),
            "gamepad" => Ok(RebindChange::Clear(DeviceKind::Gamepad)),
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}

/// The definition of a rebindable action, by id.
fn definition(id: &str) -> Option<&'static ButtonAction> {
    button_actions().iter().find(|action| action.id == id)
}

/// Ids of the actions that exist but are not rebindable (axis actions, the title moment's `AnyKey`).
pub const NOT_REBINDABLE_IDS: [&str; 4] = ["gameplay.move", "gameplay.look", "gameplay.zoom", "title.continue"];

impl BindingProfile {
    /// Bindings of `id` in this profile (the defaults when the profile does not list it).
    pub fn bindings(&self, id: &str) -> Vec<Binding> {
        self.actions
            .get(id)
            .cloned()
            .or_else(|| definition(id).map(|action| action.defaults.to_vec()))
            .unwrap_or_default()
    }

    /// The profile after applying `change` to `action_id`, or why it is refused. Pure.
    pub fn rebind(&self, action_id: &str, change: RebindChange) -> Result<Self, RebindRefusal> {
        let Some(action) = definition(action_id) else {
            if NOT_REBINDABLE_IDS.contains(&action_id) {
                return Err(RebindRefusal::NotRebindable(action_id.to_owned()));
            }
            return Err(RebindRefusal::UnknownAction(action_id.to_owned()));
        };
        let mut bindings = self.bindings(action_id);
        match change {
            RebindChange::Bind(binding) => {
                if !is_button_binding(&binding) {
                    return Err(RebindRefusal::BadBinding(format!("{binding:?}")));
                }
                let kind = device_kind(&binding);
                bindings.retain(|existing| device_kind(existing) != kind);
                bindings.push(binding);
            }
            RebindChange::Clear(kind) => bindings.retain(|existing| device_kind(existing) != kind),
        }
        if action.required && bindings.is_empty() {
            return Err(RebindRefusal::LastBinding(action_id.to_owned()));
        }
        let mut next = self.clone();
        next.actions.insert(action_id.to_owned(), bindings);
        next.check_conflicts(action_id)?;
        Ok(next)
    }

    /// Conflicts of `action_id` with the other actions of its context.
    fn check_conflicts(&self, action_id: &str) -> Result<(), RebindRefusal> {
        let Some(action) = definition(action_id) else { return Ok(()) };
        let mine = self.bindings(action_id);
        if let Some((_, other)) = reserved_inputs(action.context).into_iter().find(|(input, _)| mine.contains(input)) {
            return Err(RebindRefusal::Conflict { action: action_id.to_owned(), other: other.to_owned() });
        }
        for other in button_actions().iter().filter(|other| other.context == action.context && other.id != action_id) {
            if self.bindings(other.id).iter().any(|binding| mine.contains(binding)) {
                return Err(RebindRefusal::Conflict { action: action_id.to_owned(), other: other.id.to_owned() });
            }
        }
        Ok(())
    }

    /// Every rule of a loaded profile: the version, known button actions only, button bindings
    /// only, required actions bound, no conflicts inside a context. Pure.
    pub fn validate(&self) -> Result<(), RebindRefusal> {
        if self.version != PROFILE_VERSION {
            return Err(RebindRefusal::BadProfile(format!("version {}, expected {PROFILE_VERSION}", self.version)));
        }
        for (id, bindings) in &self.actions {
            let Some(action) = definition(id) else {
                if DEV_ONLY_ACTION_IDS.contains(&id.as_str()) {
                    // Saved by a dev build; this build has no such action (ignored, kept in the file).
                    continue;
                }
                return Err(RebindRefusal::UnknownAction(id.clone()));
            };
            if let Some(binding) = bindings.iter().find(|binding| !is_button_binding(binding)) {
                return Err(RebindRefusal::BadProfile(format!("{id}: {binding:?} is not a button binding")));
            }
            if action.required && bindings.is_empty() {
                return Err(RebindRefusal::LastBinding(id.clone()));
            }
        }
        for id in self.actions.keys().filter(|id| definition(id).is_some()) {
            self.check_conflicts(id)?;
        }
        Ok(())
    }
}

/// Keys, mouse buttons, gamepad buttons and `AnyKey`: the inputs a button action may use.
fn is_button_binding(binding: &Binding) -> bool {
    matches!(
        binding,
        Binding::Keyboard { .. } | Binding::MouseButton { .. } | Binding::GamepadButton(_) | Binding::AnyKey
    )
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;
    use proptest::prelude::*;

    use super::*;

    fn key(key: KeyCode) -> Binding {
        Binding::Keyboard { key, mod_keys: ModKeys::empty() }
    }

    #[test]
    fn default_profile_is_valid() {
        let profile = BindingProfile::default();
        assert_eq!(profile.validate(), Ok(()));
        assert!(profile.actions.contains_key("gameplay.jump"));
        assert!(profile.actions.contains_key("menu.back"));
        assert_eq!(
            profile.bindings("gameplay.jump"),
            [key(KeyCode::Space), Binding::GamepadButton(GamepadButton::South)]
        );
    }

    #[test]
    fn parse_change_reads_the_grammar() {
        assert_eq!(parse_change("key:KeyF"), Ok(RebindChange::Bind(key(KeyCode::KeyF))));
        assert_eq!(
            parse_change(" mouse:Right "),
            Ok(RebindChange::Bind(Binding::MouseButton { button: MouseButton::Right, mod_keys: ModKeys::empty() }))
        );
        assert_eq!(parse_change("pad:North"), Ok(RebindChange::Bind(Binding::GamepadButton(GamepadButton::North))));
        assert_eq!(parse_change("clear:gamepad"), Ok(RebindChange::Clear(DeviceKind::Gamepad)));
        assert_eq!(parse_change("clear:keyboard_mouse"), Ok(RebindChange::Clear(DeviceKind::KeyboardMouse)));
        for bad in
            ["", "key", "key:", "key:NoSuchKey", "pad:Sideways", "joystick:A", "clear:all", "key:Key F", "key:(x)"]
        {
            assert!(matches!(parse_change(bad), Err(RebindRefusal::BadBinding(_))), "{bad:?}");
        }
    }

    #[test]
    fn rebind_replaces_the_same_device_kind_only() {
        let profile = BindingProfile::default();
        let next = profile.rebind("gameplay.jump", RebindChange::Bind(key(KeyCode::KeyF))).expect("free key");
        assert_eq!(next.bindings("gameplay.jump"), [Binding::GamepadButton(GamepadButton::South), key(KeyCode::KeyF)]);
        let cleared = next.rebind("gameplay.jump", RebindChange::Clear(DeviceKind::Gamepad)).expect("keyboard left");
        assert_eq!(cleared.bindings("gameplay.jump"), [key(KeyCode::KeyF)]);
        assert_eq!(cleared.validate(), Ok(()));
    }

    #[test]
    fn rebind_refusals_carry_the_reason() {
        let profile = BindingProfile::default();
        assert_eq!(
            profile.rebind("gameplay.sprint", RebindChange::Bind(key(KeyCode::Space))),
            Err(RebindRefusal::Conflict { action: "gameplay.sprint".into(), other: "gameplay.jump".into() })
        );
        assert_eq!(
            profile.rebind("gameplay.teleport", RebindChange::Bind(key(KeyCode::KeyT))),
            Err(RebindRefusal::UnknownAction("gameplay.teleport".into()))
        );
        assert_eq!(
            profile.rebind("gameplay.move", RebindChange::Bind(key(KeyCode::KeyT))),
            Err(RebindRefusal::NotRebindable("gameplay.move".into()))
        );
        let keyboard_only =
            profile.rebind("gameplay.pause", RebindChange::Clear(DeviceKind::Gamepad)).expect("Esc left");
        assert_eq!(
            keyboard_only.rebind("gameplay.pause", RebindChange::Clear(DeviceKind::KeyboardMouse)),
            Err(RebindRefusal::LastBinding("gameplay.pause".into()))
        );
        // A key a non-rebindable action of the same context uses: W moves, so Jump cannot be W.
        assert_eq!(
            profile.rebind("gameplay.jump", RebindChange::Bind(key(KeyCode::KeyW))),
            Err(RebindRefusal::Conflict { action: "gameplay.jump".into(), other: "gameplay.move".into() })
        );
        assert_eq!(
            profile.rebind("gameplay.sprint", RebindChange::Bind(key(KeyCode::ArrowUp))),
            Err(RebindRefusal::Conflict { action: "gameplay.sprint".into(), other: "gameplay.zoom".into() })
        );
        assert_eq!(
            profile.rebind("title.continue", RebindChange::Bind(key(KeyCode::KeyT))),
            Err(RebindRefusal::NotRebindable("title.continue".into()))
        );
        // Same key in another context is fine: Space jumps in the game and readies in the hub.
        assert!(profile.rebind("menu.back", RebindChange::Bind(key(KeyCode::Space))).is_ok());
    }

    #[test]
    fn profile_round_trips_through_ron() {
        let profile = BindingProfile::default()
            .rebind("gameplay.crouch", RebindChange::Bind(key(KeyCode::KeyX)))
            .expect("free key");
        let text = ron::ser::to_string_pretty(&profile, ron::ser::PrettyConfig::default()).expect("serialise");
        let back: BindingProfile = ron::from_str(&text).expect("parse");
        assert_eq!(back, profile);
        assert_eq!(back.validate(), Ok(()));
    }

    #[test]
    fn validate_rejects_bad_profiles() {
        let profile = BindingProfile { version: 9, ..BindingProfile::default() };
        assert!(matches!(profile.validate(), Err(RebindRefusal::BadProfile(_))));

        let mut profile = BindingProfile::default();
        profile.actions.insert("gameplay.fly".into(), vec![key(KeyCode::KeyF)]);
        assert_eq!(profile.validate(), Err(RebindRefusal::UnknownAction("gameplay.fly".into())));

        let mut profile = BindingProfile::default();
        profile.actions.insert("gameplay.jump".into(), vec![Binding::mouse_motion()]);
        assert!(matches!(profile.validate(), Err(RebindRefusal::BadProfile(_))));

        // A dev-only action saved by a dev build is ignored by any build.
        let mut profile = BindingProfile::default();
        profile.actions.insert("gameplay.free_camera".into(), vec![key(KeyCode::F4)]);
        assert_eq!(profile.validate(), Ok(()));

        let mut profile = BindingProfile::default();
        profile.actions.insert("gameplay.pause".into(), Vec::new());
        assert_eq!(profile.validate(), Err(RebindRefusal::LastBinding("gameplay.pause".into())));

        let mut profile = BindingProfile::default();
        profile.actions.insert("gameplay.aim".into(), vec![key(KeyCode::ShiftLeft)]);
        assert!(matches!(profile.validate(), Err(RebindRefusal::Conflict { .. })));
    }

    proptest! {
        /// Any sequence of rebinds that is accepted leaves a valid profile.
        #[test]
        fn accepted_rebinds_keep_the_profile_valid(steps in prop::collection::vec((0usize..64, 0usize..64, 0u8..4), 0..30)) {
            let actions = button_actions();
            let keys = [KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyF, KeyCode::Space, KeyCode::Escape, KeyCode::Enter, KeyCode::ShiftLeft, KeyCode::KeyC];
            let pads = [GamepadButton::South, GamepadButton::East, GamepadButton::North, GamepadButton::West, GamepadButton::Start];
            let mut profile = BindingProfile::default();
            for (action, input, kind) in steps {
                let Some(action) = actions.get(action % actions.len()) else { continue };
                let change = match kind {
                    0 => RebindChange::Bind(key(keys[input % keys.len()])),
                    1 => RebindChange::Bind(Binding::GamepadButton(pads[input % pads.len()])),
                    2 => RebindChange::Clear(DeviceKind::KeyboardMouse),
                    _ => RebindChange::Clear(DeviceKind::Gamepad),
                };
                if let Ok(next) = profile.rebind(action.id, change) {
                    prop_assert_eq!(next.validate(), Ok(()));
                    profile = next;
                }
            }
        }
    }
}
