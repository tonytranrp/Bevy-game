//! [`CameraSettings`]: the player's camera options (plan s9): look feel, view, comfort, graphics.
//! Defaults come from `camera.ron`; [`CameraSettings::clamped`] keeps every value in its range.
//! Persisted as the `camera` (look, view, comfort) and `graphics` settings sections (`sections.rs`).
//!
//! Reduce motion (`AccessibilitySettings`) overrides comfort: no shake, no FOV effects, no wind sway, no
//! auto swing (orbit auto-recenter and the traversal swing) ([`CameraSettings::comfort`]).

use bevy::prelude::*;

use super::AccessibilitySettings;
use crate::sdk::camera::config::CameraTuning;
use crate::sdk::camera::modes::{ShoulderSide, ViewPrefs};
use crate::sdk::camera::render::{AntiAliasing, RenderProfileKind};

/// Look feel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookFeel {
    /// Radians per mouse pixel.
    pub sensitivity_x: f32,
    pub sensitivity_y: f32,
    pub invert_y: bool,
    /// Rotation springs on (off = raw input).
    pub smoothing: bool,
}

/// View.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewSettings {
    /// Vertical FOV (degrees, `fov.min_deg..=fov.max_deg`, default 60).
    pub fov_deg: f32,
    /// Starting boom length (m).
    pub default_distance_m: f32,
    pub shoulder: ShoulderSide,
    /// Swing behind the Sentinel after a moment of walking without look input.
    pub auto_recenter: bool,
}

/// Comfort.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComfortSettings {
    /// Shake strength 0..=1 (0-100 %).
    pub shake_strength: f32,
    /// FOV widening when sprinting.
    pub fov_effects: bool,
    /// Off by default.
    pub motion_blur: bool,
    pub wind_sway: bool,
}

/// Graphics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsSettings {
    pub profile: RenderProfileKind,
    /// Replaces the preset's anti-aliasing.
    pub aa_override: Option<AntiAliasing>,
}

/// The player's camera settings.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct CameraSettings {
    pub look: LookFeel,
    pub view: ViewSettings,
    pub comfort: ComfortSettings,
    pub graphics: GraphicsSettings,
}

/// Comfort after reduce motion. The effects are scales (0 = off, 1 = full).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveComfort {
    pub shake_strength: f32,
    pub fov_kick_scale: f32,
    pub wind_scale: f32,
    pub motion_blur: bool,
    pub auto_swing: bool,
}

impl CameraSettings {
    /// Defaults from the tuning.
    pub fn from_tuning(tuning: &CameraTuning) -> Self {
        Self {
            look: LookFeel {
                sensitivity_x: tuning.look.sensitivity_x,
                sensitivity_y: tuning.look.sensitivity_y,
                invert_y: tuning.look.invert_y,
                smoothing: true,
            },
            view: ViewSettings {
                fov_deg: tuning.fov.default_deg,
                default_distance_m: tuning.orbit.distance_m.default,
                shoulder: ShoulderSide::Right,
                auto_recenter: true,
            },
            comfort: ComfortSettings { shake_strength: 1.0, fov_effects: true, motion_blur: false, wind_sway: true },
            graphics: GraphicsSettings { profile: tuning.profiles.default, aa_override: None },
        }
    }

    /// Every value in its range (NaN -> the default).
    pub fn clamped(mut self, tuning: &CameraTuning) -> Self {
        let defaults = Self::from_tuning(tuning);
        let fix = |value: f32, default: f32, min: f32, max: f32| {
            if value.is_finite() { value.clamp(min, max) } else { default }
        };
        // Sensitivity: 0.1x .. 10x the default.
        self.look.sensitivity_x = fix(
            self.look.sensitivity_x,
            defaults.look.sensitivity_x,
            defaults.look.sensitivity_x * 0.1,
            defaults.look.sensitivity_x * 10.0,
        );
        self.look.sensitivity_y = fix(
            self.look.sensitivity_y,
            defaults.look.sensitivity_y,
            defaults.look.sensitivity_y * 0.1,
            defaults.look.sensitivity_y * 10.0,
        );
        self.view.fov_deg = fix(self.view.fov_deg, defaults.view.fov_deg, tuning.fov.min_deg, tuning.fov.max_deg);
        let distance = tuning.orbit.distance_m;
        self.view.default_distance_m = fix(self.view.default_distance_m, distance.default, distance.min, distance.max);
        self.comfort.shake_strength = fix(self.comfort.shake_strength, 1.0, 0.0, 1.0);
        self
    }

    /// Comfort with reduce motion applied.
    pub fn comfort(&self, accessibility: &AccessibilitySettings) -> EffectiveComfort {
        let calm = accessibility.reduced_motion;
        let on = |wanted: bool| if wanted && !calm { 1.0 } else { 0.0 };
        EffectiveComfort {
            shake_strength: if calm { 0.0 } else { self.comfort.shake_strength },
            fov_kick_scale: on(self.comfort.fov_effects),
            wind_scale: on(self.comfort.wind_sway),
            motion_blur: self.comfort.motion_blur && !calm,
            auto_swing: self.view.auto_recenter && !calm,
        }
    }

    /// What the modes read.
    pub fn view_prefs(&self, accessibility: &AccessibilitySettings) -> ViewPrefs {
        ViewPrefs {
            fov_deg: self.view.fov_deg,
            smooth_look: self.look.smoothing,
            auto_recenter: self.comfort(accessibility).auto_swing,
        }
    }

    /// Pure: mouse pixels -> look radians (x = yaw, y = pitch; + y looks down unless inverted).
    pub fn look_radians(&self, pixels: Vec2) -> Vec2 {
        if !pixels.is_finite() {
            return Vec2::ZERO;
        }
        let invert = if self.look.invert_y { -1.0 } else { 1.0 };
        Vec2::new(pixels.x * self.look.sensitivity_x, pixels.y * self.look.sensitivity_y * invert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn defaults_from_tuning_and_clamp() {
        let tuning = CameraTuning::fallback();
        let defaults = CameraSettings::from_tuning(&tuning);
        assert_exact_eq!(defaults.view.fov_deg, 60.0);
        assert!(!defaults.comfort.motion_blur, "motion blur off by default");
        assert_eq!(defaults.clamped(&tuning), defaults, "defaults are in range");
        let mut wild = defaults;
        wild.view.fov_deg = 120.0;
        wild.view.default_distance_m = f32::NAN;
        wild.comfort.shake_strength = 3.0;
        wild.look.sensitivity_x = 1.0;
        wild.look.sensitivity_y = -1.0;
        let fixed = wild.clamped(&tuning);
        assert_exact_eq!(fixed.view.fov_deg, tuning.fov.max_deg);
        assert_exact_eq!(fixed.view.default_distance_m, tuning.orbit.distance_m.default);
        assert_exact_eq!(fixed.comfort.shake_strength, 1.0);
        assert_exact_eq!(fixed.look.sensitivity_x, tuning.look.sensitivity_x * 10.0);
        assert_exact_eq!(fixed.look.sensitivity_y, tuning.look.sensitivity_y * 0.1);
        let mut narrow = defaults;
        narrow.view.fov_deg = 10.0;
        assert_exact_eq!(narrow.clamped(&tuning).view.fov_deg, tuning.fov.min_deg);
    }

    #[test]
    fn reduce_motion_turns_every_effect_off() {
        let settings = CameraSettings::from_tuning(&CameraTuning::fallback());
        let normal = settings.comfort(&AccessibilitySettings { reduced_motion: false, ..Default::default() });
        assert!(normal.auto_swing);
        assert_exact_eq!([normal.shake_strength, normal.fov_kick_scale, normal.wind_scale], [1.0, 1.0, 1.0]);
        let calm = settings.comfort(&AccessibilitySettings { reduced_motion: true, ..Default::default() });
        assert_eq!(
            calm,
            EffectiveComfort {
                shake_strength: 0.0,
                fov_kick_scale: 0.0,
                wind_scale: 0.0,
                motion_blur: false,
                auto_swing: false
            }
        );
        let mut off = settings;
        off.comfort.fov_effects = false;
        off.comfort.wind_sway = false;
        let off = off.comfort(&AccessibilitySettings { reduced_motion: false, ..Default::default() });
        assert_exact_eq!([off.fov_kick_scale, off.wind_scale], [0.0, 0.0]);
        assert!(
            !settings.view_prefs(&AccessibilitySettings { reduced_motion: true, ..Default::default() }).auto_recenter
        );
    }

    #[test]
    fn look_conversion() {
        let mut settings = CameraSettings::from_tuning(&CameraTuning::fallback());
        let look = settings.look_radians(Vec2::new(10.0, 10.0));
        assert!((look.x - 10.0 * settings.look.sensitivity_x).abs() < 1e-9 && look.y > 0.0);
        settings.look.invert_y = true;
        assert!(settings.look_radians(Vec2::new(0.0, 10.0)).y < 0.0);
        assert_eq!(settings.look_radians(Vec2::splat(f32::NAN)), Vec2::ZERO);
    }
}
