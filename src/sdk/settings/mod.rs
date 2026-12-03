//! User settings: accessibility.rs now; graphics.rs, controls.rs later.
//!
//! Persistence (Bevy's own `SettingsPlugin` from the `bevy_settings` feature, TOML in
//! the user's preferences folder) is planned: the resources here will gain
//! `#[derive(SettingsGroup, Reflect)]`. Bevy loads those synchronously when the
//! plugin is built, so a later "Settings" loading stage only confirms they exist.

pub mod accessibility;

use bevy::prelude::*;

pub use accessibility::AccessibilitySettings;

/// Inserts the default settings resources. Named so it does not clash with Bevy's
/// `SettingsPlugin`.
pub struct GameSettingsPlugin;

impl Plugin for GameSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AccessibilitySettings>();
    }
}
