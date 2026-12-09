//! The water material: `ExtendedMaterial<StandardMaterial, WaterExt>` with the WESL fragment shader
//! `assets/shaders/water/water.wesl` (depth-based colour and alpha from the depth prepass, shore foam,
//! scrolling noise ripples, PBR fresnel / reflections from the base). Blended, unculled, no shadows cast.
//! Tuning: `assets/config/water.ron` ([`WaterTuning`], embedded and validated, fallback on error).

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use crate::sdk::assets::embedded::{EmbeddedConfig, parse_ron};

/// Asset path of the fragment shader.
pub const WATER_SHADER: &str = "shaders/water/water.wesl";
const WATER_RON: &str = include_str!("../../../assets/config/water.ron");

/// The water material.
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExt>;

/// Shader constants (binding 100; layout mirrored in the shader's `Water`).
#[derive(Clone, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct WaterUniform {
    pub shallow: Vec4,
    pub deep: Vec4,
    pub foam: Vec4,
    /// x = absorption depth (m), y = foam band (m), z = ripple scale (1/m), w = ripple strength.
    pub params: Vec4,
    /// xy = flow (m/s along UV v / world z), z = ripple speed, w = alpha at zero thickness.
    pub flow: Vec4,
}

/// The extension.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WaterExt {
    #[uniform(100)]
    pub settings: WaterUniform,
}

impl MaterialExtension for WaterExt {
    fn fragment_shader() -> ShaderRef {
        WATER_SHADER.into()
    }
}

/// One look (lake or river).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WaterLook {
    /// sRGB colours, alpha = opacity at full depth (deep) / strength (foam).
    pub shallow: [f32; 4],
    pub deep: [f32; 4],
    pub foam: [f32; 4],
    pub absorption_m: f32,
    pub foam_m: f32,
    pub ripple_scale: f32,
    pub ripple_strength: f32,
    pub ripple_speed: f32,
    /// Flow speed along the river (m/s; 0 for still water).
    pub flow_m_s: f32,
    pub edge_alpha: f32,
    pub roughness: f32,
}

/// `assets/config/water.ron`.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct WaterTuning {
    pub version: u32,
    pub lake: WaterLook,
    pub river: WaterLook,
    /// River ribbons are this much wider than the channel (covers the banks; the depth fade hides the edge).
    pub river_widen: f32,
}

/// Why the tuning was rejected.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterTuningError(pub String);

impl std::fmt::Display for WaterTuningError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "water tuning: {}", self.0)
    }
}

/// Present when the embedded file is invalid (the fallback is in use).
#[derive(Resource, Debug, Clone)]
pub struct WaterTuningInvalid(
    #[expect(dead_code, reason = "read by the debug inspector and tests; the error is also logged")]
    pub  WaterTuningError,
);

impl WaterLook {
    fn problems(&self, name: &str, out: &mut Vec<String>) {
        let colours = self.shallow.iter().chain(&self.deep).chain(&self.foam);
        if colours.clone().any(|c| !(0.0..=1.0).contains(c)) {
            out.push(format!("{name}: colours in 0..1"));
        }
        let positive = [self.absorption_m, self.foam_m, self.ripple_scale];
        if positive.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
            out.push(format!("{name}: absorption_m, foam_m, ripple_scale > 0"));
        }
        let finite = [self.ripple_strength, self.ripple_speed, self.flow_m_s];
        if finite.iter().any(|v| !v.is_finite()) || !(0.0..=1.0).contains(&self.edge_alpha) {
            out.push(format!("{name}: finite ripple / flow, edge_alpha in 0..1"));
        }
        if !(0.02..=1.0).contains(&self.roughness) {
            out.push(format!("{name}: roughness in 0.02..1"));
        }
    }

    /// Pure: the material for this look.
    pub fn material(&self) -> WaterMaterial {
        let srgb = |c: [f32; 4]| {
            let linear = LinearRgba::from(Color::srgb(c[0], c[1], c[2]));
            Vec4::new(linear.red, linear.green, linear.blue, c[3])
        };
        ExtendedMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: self.roughness,
                reflectance: 0.5,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            },
            extension: WaterExt {
                settings: WaterUniform {
                    shallow: srgb(self.shallow),
                    deep: srgb(self.deep),
                    foam: srgb(self.foam),
                    params: Vec4::new(self.absorption_m, self.foam_m, self.ripple_scale, self.ripple_strength),
                    flow: Vec4::new(0.0, self.flow_m_s, self.ripple_speed, self.edge_alpha),
                },
            },
        }
    }
}

impl WaterTuning {
    pub fn validate(&self) -> Result<(), WaterTuningError> {
        let mut problems = Vec::new();
        if self.version != 1 {
            problems.push(format!("version {} (expected 1)", self.version));
        }
        self.lake.problems("lake", &mut problems);
        self.river.problems("river", &mut problems);
        if !(self.river_widen.is_finite() && self.river_widen >= 1.0) {
            problems.push("river_widen >= 1".to_owned());
        }
        if problems.is_empty() { Ok(()) } else { Err(WaterTuningError(problems.join("; "))) }
    }
}

impl EmbeddedConfig for WaterTuning {
    const CONFIG_NAME: &'static str = "water tuning";
    type Error = WaterTuningError;
    type ErrorResource = WaterTuningInvalid;

    fn config_text() -> &'static str {
        WATER_RON
    }

    fn parse_config(text: &str) -> Result<Self, WaterTuningError> {
        let tuning: Self = parse_ron(text).map_err(WaterTuningError)?;
        tuning.validate()?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        None
    }

    fn error_resource(error: WaterTuningError) -> WaterTuningInvalid {
        WaterTuningInvalid(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::assert_embedded_is_valid;

    #[test]
    fn embedded_tuning_is_valid_and_builds_blended_materials() {
        let tuning = assert_embedded_is_valid::<WaterTuning>();
        let lake = tuning.lake.material();
        assert!(matches!(lake.base.alpha_mode, AlphaMode::Blend));
        assert!(lake.extension.settings.params.x > 0.0);
        let mut bad = tuning.clone();
        bad.river.roughness = 0.0;
        bad.river_widen = 0.5;
        let message = bad.validate().unwrap_err().to_string();
        assert!(message.contains("roughness") && message.contains("river_widen"), "{message}");
    }
}
