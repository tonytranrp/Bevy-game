//! Input as actions (bevy_enhanced_input): devices -> bindings -> actions -> events.
//!
//! Only this module knows about keys, mouse buttons and gamepad axes. The rest
//! of the game reacts to actions (`Start<A>` / `Fire<A>` / `Complete<A>`
//! observers, or `Action<A>` values) and never reads raw keys.

pub mod actions;
pub mod bindings;
pub mod cursor;
pub mod devices;

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::sdk::schedule::{AppState, GameState};

pub use actions::{
    GameplayInput, HubBack, HubConfirm, HubInput, Look, MenuBack, MenuInput, Move, Pause, Sprint, Zoom,
};
pub use bindings::{binding_label, gameplay_context};
pub use cursor::CursorLock;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((EnhancedInputPlugin, cursor::CursorPlugin))
            .add_input_context::<GameplayInput>()
            .add_input_context::<MenuInput>()
            .add_input_context::<HubInput>()
            // Contexts switch on and off with the state, so the same Esc key
            // means "Pause" while playing, "Back" in the pause menu and
            // "Cancel ready" in the hub.
            .sync_context_to_state::<GameplayInput, GameState>()
            .sync_context_to_state::<MenuInput, GameState>()
            .sync_context_to_state::<HubInput, AppState>()
            .add_systems(OnEnter(AppState::InGame), spawn_menu_context)
            .add_systems(OnEnter(AppState::MainMenu), spawn_hub_context);
    }
}

/// The hub context lives as long as the hub.
fn spawn_hub_context(mut commands: Commands) {
    let context = commands
        .spawn((
            Name::new("HubInput"),
            HubInput,
            ContextActivity::<HubInput>::INACTIVE,
            ActiveInStates::<HubInput, AppState>::single(AppState::MainMenu),
            DespawnOnExit(AppState::MainMenu),
        ))
        .id();
    bindings::spawn_hub_actions(&mut commands, context);
}

/// The menu context is global (not tied to the player).
fn spawn_menu_context(mut commands: Commands) {
    let context = commands
        .spawn((
            Name::new("MenuInput"),
            MenuInput,
            ContextActivity::<MenuInput>::INACTIVE,
            ActiveInStates::<MenuInput, GameState>::single(GameState::Paused),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    bindings::spawn_menu_actions(&mut commands, context);
}
