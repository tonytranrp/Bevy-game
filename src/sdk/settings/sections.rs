//! The persisted settings sections of `sdk/settings` (contract C5):
//!
//! - `camera` ([`CameraSection`]): look feel, view and comfort of `CameraSettings` (validated by
//!   `CameraSettings::clamped`, ranges from `camera.ron`);
//! - `accessibility` ([`AccessibilitySection`]): `AccessibilitySettings`;
//! - `graphics` ([`GraphicsSection`]): the render profile and the anti-aliasing override. Its default apply
//!   writes `CameraSettings.graphics`; the game registers it with an apply that goes through the
//!   `CameraProfileRequested` order instead (`logic/settings`).
//!
//! The stored forms (`...V1`) are flat (`ChangeSettingRequested` keys are `<section>.<field>`), plain data, enums by
//! variant name. Their field names are file and `ChangeSettingRequested` identities: never rename one that shipped.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sdk::camera::config::CameraTuning;
use crate::sdk::camera::modes::ShoulderSide;
use crate::sdk::camera::render::{AntiAliasing, RenderProfileKind};
use crate::settings_fields;

use super::accessibility::{UI_SCALE_MAX, UI_SCALE_MIN};
use super::registry::{FieldError, SettingsSection};
use super::{AccessibilitySettings, CameraSettings};

/// Stored form of the `camera` section.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a flat settings DTO: each bool is one player option, stored and changed by name"
)]
pub struct CameraSectionV1 {
    pub sensitivity_x: f32,
    pub sensitivity_y: f32,
    pub invert_y: bool,
    pub smoothing: bool,
    pub fov_deg: f32,
    pub default_distance_m: f32,
    pub shoulder: ShoulderSide,
    pub auto_recenter: bool,
    pub shake_strength: f32,
    pub fov_effects: bool,
    pub motion_blur: bool,
    pub wind_sway: bool,
}

impl CameraSectionV1 {
    fn from_settings(settings: &CameraSettings) -> Self {
        Self {
            sensitivity_x: settings.look.sensitivity_x,
            sensitivity_y: settings.look.sensitivity_y,
            invert_y: settings.look.invert_y,
            smoothing: settings.look.smoothing,
            fov_deg: settings.view.fov_deg,
            default_distance_m: settings.view.default_distance_m,
            shoulder: settings.view.shoulder,
            auto_recenter: settings.view.auto_recenter,
            shake_strength: settings.comfort.shake_strength,
            fov_effects: settings.comfort.fov_effects,
            motion_blur: settings.comfort.motion_blur,
            wind_sway: settings.comfort.wind_sway,
        }
    }

    /// `settings` with these values (graphics untouched).
    fn into_settings(self, mut settings: CameraSettings) -> CameraSettings {
        settings.look.sensitivity_x = self.sensitivity_x;
        settings.look.sensitivity_y = self.sensitivity_y;
        settings.look.invert_y = self.invert_y;
        settings.look.smoothing = self.smoothing;
        settings.view.fov_deg = self.fov_deg;
        settings.view.default_distance_m = self.default_distance_m;
        settings.view.shoulder = self.shoulder;
        settings.view.auto_recenter = self.auto_recenter;
        settings.comfort.shake_strength = self.shake_strength;
        settings.comfort.fov_effects = self.fov_effects;
        settings.comfort.motion_blur = self.motion_blur;
        settings.comfort.wind_sway = self.wind_sway;
        settings
    }
}

/// The `camera` section.
pub struct CameraSection;

impl SettingsSection for CameraSection {
    const KEY: &'static str = "camera";
    const VERSION: u32 = 1;
    type Data = CameraSectionV1;

    fn capture(world: &World) -> Option<Self::Data> {
        world.get_resource::<CameraSettings>().map(CameraSectionV1::from_settings)
    }

    fn validate(data: Self::Data, world: &World) -> Result<Self::Data, String> {
        let (Some(settings), Some(tuning)) =
            (world.get_resource::<CameraSettings>(), world.get_resource::<CameraTuning>())
        else {
            return Err("camera settings are not available".to_owned());
        };
        Ok(CameraSectionV1::from_settings(&data.into_settings(*settings).clamped(tuning)))
    }

    fn apply(world: &mut World, data: Self::Data) {
        if let Some(mut settings) = world.get_resource_mut::<CameraSettings>() {
            let next = data.into_settings(*settings);
            if *settings != next {
                *settings = next;
            }
        }
    }

    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError> {
        settings_fields!(
            data,
            field,
            value,
            [
                sensitivity_x,
                sensitivity_y,
                invert_y,
                smoothing,
                fov_deg,
                default_distance_m,
                shoulder,
                auto_recenter,
                shake_strength,
                fov_effects,
                motion_blur,
                wind_sway,
            ]
        )
    }

    fn choices(field: &str) -> &'static [&'static str] {
        match field {
            "shoulder" => &["Left", "Centre", "Right"],
            _ => &[],
        }
    }
}

/// Stored form of the `accessibility` section. `reduce_flashing` and `ui_scale` came later: files without them
/// read as the defaults (no new section version needed, the shape only grew).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AccessibilitySectionV1 {
    pub reduced_motion: bool,
    #[serde(default)]
    pub reduce_flashing: bool,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
}

fn default_ui_scale() -> f32 {
    AccessibilitySettings::default().ui_scale
}

/// The `accessibility` section.
pub struct AccessibilitySection;

impl SettingsSection for AccessibilitySection {
    const KEY: &'static str = "accessibility";
    const VERSION: u32 = 1;
    type Data = AccessibilitySectionV1;

    fn capture(world: &World) -> Option<Self::Data> {
        world.get_resource::<AccessibilitySettings>().map(|settings| AccessibilitySectionV1 {
            reduced_motion: settings.reduced_motion,
            reduce_flashing: settings.reduce_flashing,
            ui_scale: settings.ui_scale,
        })
    }

    fn validate(data: Self::Data, _world: &World) -> Result<Self::Data, String> {
        if !AccessibilitySettings::ui_scale_ok(data.ui_scale) {
            return Err(format!("ui_scale {} is outside {UI_SCALE_MIN}..={UI_SCALE_MAX}", data.ui_scale));
        }
        Ok(data)
    }

    fn apply(world: &mut World, data: Self::Data) {
        let wanted = AccessibilitySettings {
            reduced_motion: data.reduced_motion,
            reduce_flashing: data.reduce_flashing,
            ui_scale: data.ui_scale,
        };
        if let Some(mut settings) = world.get_resource_mut::<AccessibilitySettings>() {
            settings.set_if_neq(wanted);
        }
    }

    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError> {
        settings_fields!(data, field, value, [reduced_motion, reduce_flashing, ui_scale])
    }
}

/// Stored form of the `graphics` section.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GraphicsSectionV1 {
    pub profile: RenderProfileKind,
    /// Replaces the preset's anti-aliasing (`None` = the preset's).
    pub aa_override: Option<AntiAliasing>,
}

/// The `graphics` section.
pub struct GraphicsSection;

impl SettingsSection for GraphicsSection {
    const KEY: &'static str = "graphics";
    const VERSION: u32 = 1;
    type Data = GraphicsSectionV1;

    fn capture(world: &World) -> Option<Self::Data> {
        world.get_resource::<CameraSettings>().map(|settings| GraphicsSectionV1 {
            profile: settings.graphics.profile,
            aa_override: settings.graphics.aa_override,
        })
    }

    fn validate(data: Self::Data, _world: &World) -> Result<Self::Data, String> {
        Ok(data)
    }

    fn apply(world: &mut World, data: Self::Data) {
        if let Some(mut settings) = world.get_resource_mut::<CameraSettings>() {
            if settings.graphics.profile != data.profile {
                settings.graphics.profile = data.profile;
            }
            if settings.graphics.aa_override != data.aa_override {
                settings.graphics.aa_override = data.aa_override;
            }
        }
    }

    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError> {
        settings_fields!(data, field, value, [profile, aa_override])
    }

    fn choices(field: &str) -> &'static [&'static str] {
        match field {
            "profile" => &["Low", "Medium", "High", "Ultra"],
            // `None` = the preset's own anti-aliasing.
            "aa_override" => &["None", "Some(Off)", "Some(Fxaa)", "Some(Smaa)", "Some(Taa)"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every listed choice parses as its field, and the stored text of each value is one of the choices (so a
    /// settings screen can find the current one).
    #[test]
    fn choices_parse_and_cover_the_stored_text() {
        let mut camera = CameraSectionV1::from_settings(&CameraSettings::from_tuning(&CameraTuning::fallback()));
        for choice in CameraSection::choices("shoulder") {
            CameraSection::set_field(&mut camera, "shoulder", choice).expect("a shoulder choice parses");
            let text = ron::to_string(&camera.shoulder).expect("serialises");
            assert_eq!(&text, choice);
        }
        let mut graphics = GraphicsSectionV1 { profile: RenderProfileKind::High, aa_override: None };
        for field in ["profile", "aa_override"] {
            for choice in GraphicsSection::choices(field) {
                GraphicsSection::set_field(&mut graphics, field, choice).expect("a graphics choice parses");
                let text = match field {
                    "profile" => ron::to_string(&graphics.profile),
                    _ => ron::to_string(&graphics.aa_override),
                }
                .expect("serialises");
                assert_eq!(&text, choice);
            }
        }
        assert!(CameraSection::choices("fov_deg").is_empty() && AccessibilitySection::choices("ui_scale").is_empty());
    }

    /// The accessibility section: the new fields read from old files, validate their range and set by name.
    #[test]
    fn accessibility_fields_validate_and_old_files_still_load() {
        let world = World::new();
        let old: AccessibilitySectionV1 = ron::from_str("(reduced_motion: true)").expect("an old section parses");
        assert_eq!((old.reduce_flashing, old.ui_scale.to_bits()), (false, 1.0f32.to_bits()));

        let mut data = old;
        AccessibilitySection::set_field(&mut data, "ui_scale", "1.5").expect("a known field");
        AccessibilitySection::set_field(&mut data, "reduce_flashing", "true").expect("a known field");
        assert!(AccessibilitySection::validate(data, &world).is_ok());
        AccessibilitySection::set_field(&mut data, "ui_scale", "5.0").expect("parses");
        assert!(AccessibilitySection::validate(data, &world).is_err(), "out of range");

        let mut app_world = World::new();
        app_world.insert_resource(AccessibilitySettings::default());
        AccessibilitySection::apply(
            &mut app_world,
            AccessibilitySectionV1 { reduced_motion: false, reduce_flashing: true, ui_scale: 1.25 },
        );
        let live = app_world.resource::<AccessibilitySettings>();
        assert!(live.reduce_flashing && (live.ui_scale - 1.25).abs() < 1e-6);
    }
}
