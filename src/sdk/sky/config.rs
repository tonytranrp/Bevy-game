//! Sky tuning from `assets/config/sky.ron`, embedded at compile time.
//!
//! Parsed and validated while the app is built by the shared loader (`sdk::assets::embedded`).
//! A valid file is inserted as [`SkyTuning`]; an invalid one logs an error, inserts
//! [`SkyTuningError`] and [`SkyTuning::fallback`], never a panic. [`SkyTuning::validate`] also guarantees that the cascade builder's
//! assertions cannot fire.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::{EmbeddedConfig, install_config, parse_ron};

const TUNING_RON: &str = include_str!("../../../assets/config/sky.ron");

/// The sun light.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SunTuning {
    /// Illuminance above the atmosphere (lux).
    pub peak_illuminance_lux: f32,
    /// Elevation (degrees) of full light / no light.
    pub full_at_deg: f32,
    pub zero_at_deg: f32,
    /// Light colour (sRGB 0..1).
    pub color: [f32; 3],
    /// Apparent disk diameter (degrees) and brightness multiplier.
    pub disk_angular_size_deg: f32,
    pub disk_intensity: f32,
    /// Shadow biases.
    pub shadow_depth_bias: f32,
    pub shadow_normal_bias: f32,
}

/// The moon light.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MoonTuning {
    /// Full-moon illuminance (lux).
    pub full_illuminance_lux: f32,
    pub full_at_deg: f32,
    pub zero_at_deg: f32,
    pub color: [f32; 3],
    pub disk_angular_size_deg: f32,
    pub disk_intensity: f32,
    /// Cast shadow maps.
    pub shadows: bool,
}

/// Camera exposure and fill light by daylight.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExposureTuning {
    pub day_ev100: f32,
    pub night_ev100: f32,
    /// Sun elevation (degrees) of full day / full night.
    pub day_at_deg: f32,
    pub night_at_deg: f32,
    /// Ambient fill (cd/m^2) on sky cameras.
    pub ambient_day_nits: f32,
    pub ambient_night_nits: f32,
}

/// Atmosphere lighting.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AtmosphereTuning {
    /// Environment light multiplier (1 = physical).
    pub environment_intensity: f32,
    /// Environment cubemap size (power of two).
    pub environment_size: u32,
    /// Aerial-perspective LUT range (m).
    pub aerial_view_max_distance_m: f32,
}

/// Cascaded shadow maps of the sun.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ShadowTuning {
    pub cascades: usize,
    pub minimum_distance_m: f32,
    pub first_cascade_far_bound_m: f32,
    pub maximum_distance_m: f32,
    pub overlap_proportion: f32,
    /// Per-cascade map size (power of two).
    pub map_size: usize,
}

/// One distance-fog look.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FogPreset {
    /// Distance (m) where contrast falls to the Koschmieder threshold.
    pub visibility_m: f32,
    /// Fog colour (sRGB, daytime brightness).
    pub color: [f32; 3],
    /// Tints of absorption and in-scattering (sRGB).
    pub extinction: [f32; 3],
    pub inscattering: [f32; 3],
    /// Glow around the sun: colour, strength (0..1) and concentration.
    pub sun_glow: [f32; 3],
    pub sun_glow_strength: f32,
    pub sun_glow_exponent: f32,
}

/// The fog presets.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FogTuning {
    pub clear: FogPreset,
    pub haze: FogPreset,
    pub fog: FogPreset,
    /// Fog colour brightness at night (0..1 of the day colour).
    pub night_brightness: f32,
}

/// All sky tuning (one file, embedded at compile time).
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct SkyTuning {
    /// Schema version (1).
    pub version: u32,
    pub sun: SunTuning,
    pub moon: MoonTuning,
    pub exposure: ExposureTuning,
    pub atmosphere: AtmosphereTuning,
    pub shadows: ShadowTuning,
    pub fog: FogTuning,
}

/// Why the sky tuning was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SkyTuningErrorKind {
    #[error("cannot parse sky tuning: {0}")]
    Parse(String),
    #[error("unsupported sky tuning version {0}")]
    Version(u32),
    #[error("invalid value in sky tuning: {0}")]
    BadValue(String),
}

/// Present (next to the fallback tuning) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct SkyTuningError(
    #[expect(dead_code, reason = "read by the debug inspector and tests; the error is also logged")]
    pub  SkyTuningErrorKind,
);

fn bad(what: impl Into<String>) -> SkyTuningErrorKind {
    SkyTuningErrorKind::BadValue(what.into())
}

fn finite(values: &[f32]) -> bool {
    values.iter().all(|v| v.is_finite())
}

fn unit_color(color: [f32; 3]) -> bool {
    color.iter().all(|c| c.is_finite() && (0.0..=1.0).contains(c))
}

impl SkyTuning {
    /// Parses and validates a tuning file.
    pub fn parse(text: &str) -> Result<Self, SkyTuningErrorKind> {
        let tuning: Self = parse_ron(text).map_err(SkyTuningErrorKind::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    /// The text compiled into the binary.
    #[cfg(test)]
    pub fn embedded_text() -> &'static str {
        TUNING_RON
    }

    /// Checks every rule. Pure.
    pub fn validate(&self) -> Result<(), SkyTuningErrorKind> {
        if self.version != 1 {
            return Err(SkyTuningErrorKind::Version(self.version));
        }
        let sun = &self.sun;
        if !(finite(&[sun.peak_illuminance_lux, sun.disk_intensity, sun.shadow_depth_bias, sun.shadow_normal_bias])
            && sun.peak_illuminance_lux >= 0.0
            && sun.disk_intensity >= 0.0)
        {
            return Err(bad("sun illuminance, disk intensity and biases must be finite and non-negative"));
        }
        if !(finite(&[sun.full_at_deg, sun.zero_at_deg]) && sun.full_at_deg > sun.zero_at_deg) {
            return Err(bad("sun.full_at_deg must be above sun.zero_at_deg"));
        }
        if !(unit_color(sun.color) && (0.0..=5.0).contains(&sun.disk_angular_size_deg)) {
            return Err(bad("sun colour or disk size"));
        }
        let moon = &self.moon;
        if !(finite(&[moon.full_illuminance_lux, moon.disk_intensity])
            && moon.full_illuminance_lux >= 0.0
            && moon.disk_intensity >= 0.0)
        {
            return Err(bad("moon illuminance and disk intensity must be finite and non-negative"));
        }
        if !(finite(&[moon.full_at_deg, moon.zero_at_deg]) && moon.full_at_deg > moon.zero_at_deg) {
            return Err(bad("moon.full_at_deg must be above moon.zero_at_deg"));
        }
        if !(unit_color(moon.color) && (0.0..=5.0).contains(&moon.disk_angular_size_deg)) {
            return Err(bad("moon colour or disk size"));
        }
        let exposure = &self.exposure;
        if !(finite(&[exposure.day_ev100, exposure.night_ev100, exposure.day_at_deg, exposure.night_at_deg])
            && exposure.day_at_deg > exposure.night_at_deg
            && (-10.0..=20.0).contains(&exposure.day_ev100)
            && (-10.0..=20.0).contains(&exposure.night_ev100))
        {
            return Err(bad("exposure: EV100 in -10..=20 and day_at_deg above night_at_deg"));
        }
        if !(finite(&[exposure.ambient_day_nits, exposure.ambient_night_nits])
            && exposure.ambient_day_nits >= 0.0
            && exposure.ambient_night_nits >= 0.0)
        {
            return Err(bad("ambient nits must be non-negative"));
        }
        let atmosphere = &self.atmosphere;
        if !(atmosphere.environment_intensity.is_finite() && atmosphere.environment_intensity >= 0.0) {
            return Err(bad("atmosphere.environment_intensity"));
        }
        if !(atmosphere.environment_size.is_power_of_two() && (16..=1024).contains(&atmosphere.environment_size)) {
            return Err(bad("atmosphere.environment_size must be a power of two in 16..=1024"));
        }
        if !(atmosphere.aerial_view_max_distance_m.is_finite() && atmosphere.aerial_view_max_distance_m > 0.0) {
            return Err(bad("atmosphere.aerial_view_max_distance_m"));
        }
        self.shadows.validate()?;
        self.fog.validate()
    }

    /// Safe tuning used when the file is invalid (plain daylight, light haze). Passes
    /// [`Self::validate`].
    pub fn fallback() -> Self {
        let preset = |visibility_m: f32| FogPreset {
            visibility_m,
            color: [0.65, 0.7, 0.78],
            extinction: [0.4, 0.5, 0.6],
            inscattering: [0.75, 0.8, 0.9],
            sun_glow: [1.0, 0.9, 0.75],
            sun_glow_strength: 0.1,
            sun_glow_exponent: 16.0,
        };
        Self {
            version: 1,
            sun: SunTuning {
                peak_illuminance_lux: 120_000.0,
                full_at_deg: 2.0,
                zero_at_deg: -4.0,
                color: [1.0, 1.0, 1.0],
                disk_angular_size_deg: 0.53,
                disk_intensity: 1.0,
                shadow_depth_bias: 0.02,
                shadow_normal_bias: 1.8,
            },
            moon: MoonTuning {
                full_illuminance_lux: 0.3,
                full_at_deg: 4.0,
                zero_at_deg: -2.0,
                color: [0.75, 0.82, 1.0],
                disk_angular_size_deg: 0.52,
                disk_intensity: 1.0,
                shadows: false,
            },
            exposure: ExposureTuning {
                day_ev100: 13.5,
                night_ev100: -1.5,
                day_at_deg: 8.0,
                night_at_deg: -14.0,
                ambient_day_nits: 0.0,
                ambient_night_nits: 0.004,
            },
            atmosphere: AtmosphereTuning {
                environment_intensity: 1.0,
                environment_size: 128,
                aerial_view_max_distance_m: 32_000.0,
            },
            shadows: ShadowTuning {
                cascades: 4,
                minimum_distance_m: 0.1,
                first_cascade_far_bound_m: 14.0,
                maximum_distance_m: 360.0,
                overlap_proportion: 0.2,
                map_size: 2048,
            },
            fog: FogTuning {
                clear: preset(14_000.0),
                haze: preset(2_600.0),
                fog: preset(280.0),
                night_brightness: 0.02,
            },
        }
    }
}

impl ShadowTuning {
    /// The rules `CascadeShadowConfigBuilder::build` asserts, plus sane sizes.
    pub fn validate(&self) -> Result<(), SkyTuningErrorKind> {
        if !(1..=4).contains(&self.cascades) {
            return Err(bad("shadows.cascades must be 1..=4"));
        }
        let distances = [self.minimum_distance_m, self.first_cascade_far_bound_m, self.maximum_distance_m];
        if !finite(&distances) || self.minimum_distance_m < 0.0 {
            return Err(bad("shadow distances must be finite, minimum non-negative"));
        }
        if self.cascades > 1 && self.minimum_distance_m >= self.first_cascade_far_bound_m {
            return Err(bad("shadows.minimum_distance_m must be below first_cascade_far_bound_m"));
        }
        if self.maximum_distance_m <= self.minimum_distance_m
            || self.maximum_distance_m < self.first_cascade_far_bound_m
        {
            return Err(bad("shadows.maximum_distance_m must exceed the other distances"));
        }
        if !(self.overlap_proportion.is_finite() && (0.0..1.0).contains(&self.overlap_proportion)) {
            return Err(bad("shadows.overlap_proportion must be in 0..1"));
        }
        if !(self.map_size.is_power_of_two() && (256..=8192).contains(&self.map_size)) {
            return Err(bad("shadows.map_size must be a power of two in 256..=8192"));
        }
        Ok(())
    }
}

impl FogPreset {
    fn validate(&self, name: &str) -> Result<(), SkyTuningErrorKind> {
        let colors = [self.color, self.extinction, self.inscattering, self.sun_glow];
        if !(self.visibility_m.is_finite() && self.visibility_m > 0.0) {
            return Err(bad(format!("fog.{name}.visibility_m must be positive")));
        }
        if !colors.iter().all(|&c| unit_color(c)) {
            return Err(bad(format!("fog.{name}: colours must be 0..=1")));
        }
        if !(finite(&[self.sun_glow_strength, self.sun_glow_exponent])
            && (0.0..=1.0).contains(&self.sun_glow_strength)
            && self.sun_glow_exponent > 0.0)
        {
            return Err(bad(format!("fog.{name}: sun glow strength 0..=1, exponent positive")));
        }
        Ok(())
    }
}

impl FogTuning {
    fn validate(&self) -> Result<(), SkyTuningErrorKind> {
        self.clear.validate("clear")?;
        self.haze.validate("haze")?;
        self.fog.validate("fog")?;
        if !(self.night_brightness.is_finite() && (0.0..=1.0).contains(&self.night_brightness)) {
            return Err(bad("fog.night_brightness must be 0..=1"));
        }
        Ok(())
    }
}

impl EmbeddedConfig for SkyTuning {
    const CONFIG_NAME: &'static str = "sky tuning";
    type Error = SkyTuningErrorKind;
    type ErrorResource = SkyTuningError;

    fn config_text() -> &'static str {
        TUNING_RON
    }

    fn parse_config(text: &str) -> Result<Self, SkyTuningErrorKind> {
        Self::parse(text)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: SkyTuningErrorKind) -> SkyTuningError {
        SkyTuningError(error)
    }
}

/// Inserts [`SkyTuning`] (valid file or fallback) and, on error, [`SkyTuningError`].
pub fn plugin(app: &mut App) {
    install_config::<SkyTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn shared_loader_installs_the_file_or_error_and_fallback() {
        assert_eq!(assert_embedded_is_valid::<SkyTuning>().version, 1);
        let message = assert_broken_text_installs_error_and_fallback::<SkyTuning>();
        assert!(message.starts_with("cannot parse sky tuning"), "{message}");
        let mut app = App::new();
        crate::sdk::assets::embedded::install_config_from_text::<SkyTuning>(&mut app, "(");
        assert_eq!(
            app.world().get_resource::<SkyTuning>(),
            Some(&SkyTuning::fallback()),
            "the fallback is the built-in one"
        );
    }

    fn embedded() -> SkyTuning {
        SkyTuning::parse(SkyTuning::embedded_text()).expect("embedded sky.ron is valid")
    }

    #[test]
    fn embedded_and_fallback_are_valid() {
        let tuning = embedded();
        assert_eq!(tuning.shadows.cascades, 4);
        assert!((300.0..=400.0).contains(&tuning.shadows.maximum_distance_m));
        SkyTuning::fallback().validate().expect("fallback valid");
    }

    #[test]
    fn rejects_bad_values() {
        assert!(matches!(SkyTuning::parse("()"), Err(SkyTuningErrorKind::Parse(_))));
        let mut t = embedded();
        t.version = 3;
        assert_eq!(t.validate(), Err(SkyTuningErrorKind::Version(3)));
        let cases: Vec<fn(&mut SkyTuning)> = vec![
            |t| t.sun.peak_illuminance_lux = -1.0,
            |t| t.sun.full_at_deg = t.sun.zero_at_deg,
            |t| t.sun.color = [1.5, 1.0, 1.0],
            |t| t.moon.full_illuminance_lux = f32::NAN,
            |t| t.moon.zero_at_deg = 10.0,
            |t| t.exposure.day_ev100 = 40.0,
            |t| t.exposure.night_at_deg = 20.0,
            |t| t.exposure.ambient_night_nits = -0.1,
            |t| t.atmosphere.environment_size = 100,
            |t| t.atmosphere.aerial_view_max_distance_m = 0.0,
            |t| t.shadows.cascades = 0,
            |t| t.shadows.cascades = 5,
            |t| t.shadows.minimum_distance_m = 20.0,
            |t| t.shadows.maximum_distance_m = 5.0,
            |t| t.shadows.overlap_proportion = 1.0,
            |t| t.shadows.map_size = 3000,
            |t| t.fog.clear.visibility_m = 0.0,
            |t| t.fog.haze.extinction = [0.0, -0.1, 0.0],
            |t| t.fog.fog.sun_glow_exponent = 0.0,
            |t| t.fog.night_brightness = 2.0,
        ];
        for (index, case) in cases.into_iter().enumerate() {
            let mut t = embedded();
            case(&mut t);
            assert!(matches!(t.validate(), Err(SkyTuningErrorKind::BadValue(_))), "case {index}");
        }
    }
}
