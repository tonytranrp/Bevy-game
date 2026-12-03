//! Accessibility options (bevy-a11y skill: reduced motion first).

use bevy::prelude::*;

/// Player accessibility options. Persisted later through Bevy's `SettingsPlugin`
/// (`#[derive(SettingsGroup, Reflect)]` + `#[reflect(Resource, SettingsGroup, Default)]`).
#[derive(Resource, Debug, Clone, PartialEq, Default)]
pub struct AccessibilitySettings {
    /// Replace animation with instant changes: no bar easing, no spinners,
    /// no fades, no growth-line glow pulse.
    pub reduced_motion: bool,
}
