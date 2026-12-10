//! Accessibility options (bevy-a11y skill: reduced motion first, then flashing and text size).
//!
//! - `reduced_motion`: instant changes instead of animation (bars, spinners, fades, glow pulses, camera comfort).
//! - `reduce_flashing`: the front-end glow pulse keeps a quarter of its swing and the visor power-up ramps in over
//!   [`REDUCED_FLASH_VISOR_RAMP_SECS`] instead of flashing on (photosensitivity: no sudden full-brightness steps).
//! - `ui_scale`: text size of the toasts, the HUD and the pause menu, [`UI_SCALE_MIN`]..=[`UI_SCALE_MAX`].

use bevy::prelude::*;

/// Smallest text scale (below it the HUD and toast text gets hard to read at 720p).
pub const UI_SCALE_MIN: f32 = 0.75;
/// Largest text scale (the pause menu and toasts still fit a 1280 x 720 window).
pub const UI_SCALE_MAX: f32 = 2.0;
/// With `reduce_flashing`: the share of the glow pulse's swing that is kept.
pub const REDUCED_FLASH_PULSE_SCALE: f32 = 0.25;
/// With `reduce_flashing`: real seconds the visor glow needs from off to full (it never jumps).
pub const REDUCED_FLASH_VISOR_RAMP_SECS: f32 = 1.2;

/// Player accessibility options. Persisted as the `accessibility` settings section (`sections.rs`).
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct AccessibilitySettings {
    /// Replace animation with instant changes: no bar easing, no spinners,
    /// no fades, no growth-line glow pulse.
    pub reduced_motion: bool,
    /// Damp flashes: the glow pulse and the visor power-up (see the module doc).
    pub reduce_flashing: bool,
    /// Text scale of the toasts, the HUD and the pause menu (1 = as designed).
    pub ui_scale: f32,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self { reduced_motion: false, reduce_flashing: false, ui_scale: 1.0 }
    }
}

impl AccessibilitySettings {
    /// Whether `scale` is an allowed `ui_scale`.
    pub fn ui_scale_ok(scale: f32) -> bool {
        scale.is_finite() && (UI_SCALE_MIN..=UI_SCALE_MAX).contains(&scale)
    }

    /// The text scale to use (an out-of-range value, e.g. set in code, falls back into the range).
    pub fn text_scale(&self) -> f32 {
        if self.ui_scale.is_finite() { self.ui_scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX) } else { 1.0 }
    }

    /// The glow pulse to show for the animated `pulse` (0 = rest).
    pub fn damped_pulse(&self, pulse: f32) -> f32 {
        if self.reduce_flashing { pulse * REDUCED_FLASH_PULSE_SCALE } else { pulse }
    }

    /// The visor glow to show after `dt` real seconds, from `shown` toward the animated `target`: with
    /// `reduce_flashing` it moves at most `dt / REDUCED_FLASH_VISOR_RAMP_SECS` per step, else it follows at once.
    pub fn damped_visor(&self, shown: f32, target: f32, dt: f32) -> f32 {
        if !self.reduce_flashing {
            return target;
        }
        let step = (dt.max(0.0) / REDUCED_FLASH_VISOR_RAMP_SECS).max(0.0);
        shown + (target - shown).clamp(-step, step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flashing_is_damped_only_when_asked() {
        let calm = AccessibilitySettings { reduce_flashing: true, ..default() };
        let normal = AccessibilitySettings::default();
        assert!((calm.damped_pulse(1.0) - REDUCED_FLASH_PULSE_SCALE).abs() < 1e-6);
        assert!((normal.damped_pulse(1.0) - 1.0).abs() < 1e-6);
        // The visor jumps 0 -> 1 normally; damped, one 60 Hz frame moves it by 1 / (60 * ramp).
        assert!((normal.damped_visor(0.0, 1.0, 1.0 / 60.0) - 1.0).abs() < 1e-6);
        let step = calm.damped_visor(0.0, 1.0, 1.0 / 60.0);
        assert!(step > 0.0 && step < 0.05, "{step}");
        let mut shown = 0.0;
        for _ in 0..200 {
            shown = calm.damped_visor(shown, 1.0, 1.0 / 60.0);
        }
        assert!((shown - 1.0).abs() < 1e-6, "it still arrives: {shown}");
    }

    #[test]
    fn ui_scale_range() {
        assert!(AccessibilitySettings::ui_scale_ok(1.0) && AccessibilitySettings::ui_scale_ok(UI_SCALE_MAX));
        assert!(!AccessibilitySettings::ui_scale_ok(0.5) && !AccessibilitySettings::ui_scale_ok(f32::NAN));
        let wild = AccessibilitySettings { ui_scale: 9.0, ..default() };
        assert!((wild.text_scale() - UI_SCALE_MAX).abs() < 1e-6);
    }
}
