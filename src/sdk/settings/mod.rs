//! User settings and their persistence.
//!
//! - `accessibility.rs`, `camera.rs`: the live settings resources (`CameraSettings` is inserted by `sdk/camera`,
//!   its defaults come from `camera.ron`).
//! - `registry.rs`: the settings-section registry (contract C5): `SettingsSection`, `register_settings_section`.
//! - `sections.rs`: the `camera`, `accessibility` and `graphics` sections.
//! - `persist.rs`: the settings file format (plain RON, unknown sections preserved).
//! - `policy.rs`: `assets/config/settings.ron` (debounce, backups, size limit).
//!
//! Loading at startup, debounced saving and the `ChangeSettingRequested` order live in `logic/settings`. Bevy's own
//! `SettingsPlugin` is not used: the registry keeps stable keys and versions per section, preserves unknown
//! sections and writes through the crash-safe save storage.

pub mod accessibility;
pub mod camera;
pub mod fields;
pub mod persist;
pub mod policy;
pub mod registry;
pub mod sections;

use bevy::prelude::*;

pub use accessibility::AccessibilitySettings;
pub use camera::CameraSettings;
pub use policy::SettingsPolicy;
pub use registry::{RegisterSettingsSection, SettingsRegistry};

use crate::sdk::assets::embedded;

/// Inserts the default settings resources and registers the `camera` and `accessibility` sections. Named so
/// it does not clash with Bevy's `SettingsPlugin`. `CameraSettings` is inserted by `sdk/camera` (its defaults
/// come from `camera.ron`); `graphics` is registered by `logic/settings` (it applies through an order).
pub struct GameSettingsPlugin;

impl Plugin for GameSettingsPlugin {
    fn build(&self, app: &mut App) {
        embedded::install::<SettingsPolicy>(app);
        app.init_resource::<AccessibilitySettings>()
            .init_resource::<SettingsRegistry>()
            .register_settings_section::<sections::CameraSection>()
            .register_settings_section::<sections::AccessibilitySection>();
    }
}
