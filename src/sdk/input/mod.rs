//! Input as actions (`bevy_enhanced_input`): devices -> bindings -> actions -> events.
//!
//! Only this module knows about keys, mouse buttons and gamepad axes. The rest
//! of the game reacts to actions (`Start<A>` / `Fire<A>` / `Complete<A>`
//! observers, or `Action<A>` values) and never reads raw keys.

pub mod actions;
pub mod apply;
pub mod bindings;
pub mod cursor;
pub mod devices;
pub mod prelude;
pub mod rebind;
pub mod settings;

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::sdk::schedule::{AppState, GameState, HubIntro};
use crate::sdk::settings::RegisterSettingsSection;

// Contexts registered below; other layers import actions and contexts from `prelude`.
use actions::{GameplayInput, HubInput, LoadingInput, MenuInput, TitleInput};
pub use apply::{InputActionId, apply_action};
pub use bindings::{
    gameplay_context, gameplay_prompts, loading_prompts_for, spawn_loading_actions, spawn_title_actions,
};
pub use cursor::CursorLock;
pub use rebind::BindingProfile;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((EnhancedInputPlugin, cursor::CursorPlugin, devices::plugin))
            // The active bindings: the defaults, then the saved rebinds (settings section `input_bindings`).
            .init_resource::<BindingProfile>()
            .register_settings_section::<settings::InputBindingsSection>()
            // Before the actions are evaluated, so a new context never acts on its defaults for a frame.
            .add_systems(PreUpdate, apply::apply_profile_to_new_actions.before(EnhancedInputSystems::Prepare))
            .add_input_context::<GameplayInput>()
            .add_input_context::<MenuInput>()
            .add_input_context::<HubInput>()
            // Active while its entity exists (no state sync): `logic/loading` spawns it
            // when a loading stage is blocked and despawns it when resolved.
            .add_input_context::<LoadingInput>()
            // Same: `logic/frontend` spawns it for the boot title moment.
            .add_input_context::<TitleInput>()
            // Contexts switch on and off with the state, so the same Esc key
            // means "Pause" while playing, "Back" in the pause menu and
            // "Cancel ready" in the hub (only once its intro cinematic is over).
            .sync_context_to_state::<GameplayInput, GameState>()
            .sync_context_to_state::<MenuInput, GameState>()
            .sync_context_to_state::<HubInput, HubIntro>()
            .add_systems(OnEnter(AppState::InGame), spawn_menu_context)
            .add_systems(OnEnter(AppState::MainMenu), spawn_hub_context);
    }
}

/// The hub context lives as long as the hub; it is active only in `HubIntro::Ready`.
fn spawn_hub_context(mut commands: Commands) {
    let context = commands
        .spawn((
            Name::new("HubInput"),
            HubInput,
            ContextActivity::<HubInput>::INACTIVE,
            ActiveInStates::<HubInput, HubIntro>::single(HubIntro::Ready),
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
