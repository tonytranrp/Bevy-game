//! The input vocabulary for code outside `sdk/`: `use crate::sdk::input::prelude::*;`.
//!
//! Rule (CLAUDE.md, enforced by `tests/architecture.rs`): only `src/sdk/` imports third-party
//! game crates. Gameplay, loading, lobby and UI code react to *actions*, so they need a few
//! `bevy_enhanced_input` types: the observer events (`Start<A>`, `Fire<A>`, ...), the action
//! components (`Action<A>`, `ActionEvents`) and the relationships between contexts, actions and
//! bindings (to read live bindings for prompts). This module re-exports exactly what that code
//! uses (the compiler rejects unused re-exports), plus the game's own contexts and actions, so the
//! crate stays swappable behind `sdk/input`.
//! Keys, buttons and modifiers stay private to `sdk/input` (`bindings.rs`).

/// `On<Start<A>>`: the action was pressed / began (once per press with a `Press` condition).
/// Add `Fire`, `Ongoing`, `Complete`, `Cancel` here when code outside `sdk` first needs them.
pub use bevy_enhanced_input::prelude::Start;

/// Relationships for reading live bindings (prompts): an action entity is `ActionOf<C>` its
/// context; the action holds `Bindings` (its binding entities), each with a `Binding` (the
/// physical input; label it with [`binding_label`]).
pub use bevy_enhanced_input::prelude::{ActionOf, Binding, Bindings};

/// Action state read by the gameplay bridge (`logic/player/input.rs`): a context entity holds
/// `Actions<C>` (its action entities); each has `Action<A>` (the typed value) and `ActionEvents`
/// (this frame's start / fire / complete flags).
pub use bevy_enhanced_input::prelude::{Action, ActionEvents, Actions};

/// Test vocabulary: `BindingOf` (binding -> action), `ContextActivity<C>` (is a context on),
/// `TriggerState` (to build action events by hand).
#[cfg(test)]
pub use bevy_enhanced_input::prelude::{BindingOf, ContextActivity, TriggerState};

#[cfg(feature = "dev")]
pub use super::actions::DevFreeCam;
#[cfg(test)]
pub use super::actions::MenuInput;
pub use super::actions::{
    Aim, Continue, Crouch, GameplayInput, HubBack, HubConfirm, HubNewGame, Jump, LoadingBack, LoadingConfirm,
    LoadingInput, LoadingSkip, Look, MenuBack, Move, Pause, Recenter, Sprint, SwitchShoulder, TitleInput, WalkToggle,
    Zoom,
};
pub use super::bindings::binding_label;
pub use super::cursor::CursorLock;
