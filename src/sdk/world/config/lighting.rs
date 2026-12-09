//! The no-region fallback scene's tuning, from `assets/config/lighting.ron` (embedded, validated; invalid ->
//! `DataError<FallbackSceneConfig>` + the built-in fallback): its point light and its floor and boxes. Read by
//! `scene/world/levels/test_level.rs` and `scene/world/lighting/lights.rs`.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::{WorldDataError, check_non_negative, check_positive, check_unit};

const LIGHTING_RON: &str = include_str!("../../../../assets/config/lighting.ron");

/// The fallback scene.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct FallbackSceneConfig {
    /// Schema version (1).
    pub version: u32,
    pub fallback_light: FallbackLight,
    pub fallback_level: FallbackLevel,
}

/// The point light.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FallbackLight {
    /// sRGB 0..1.
    pub color: [f32; 3],
    pub intensity_lm: f32,
    pub range_m: f32,
    pub position: [f32; 3],
    pub shadows: bool,
}

/// The floor and the boxes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FallbackLevel {
    pub floor_half_size_m: f32,
    /// sRGB 0..1.
    pub color: [f32; 3],
    pub boxes: Vec<FallbackBox>,
}

/// One box.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FallbackBox {
    pub size_m: [f32; 3],
    pub position: [f32; 3],
}

impl EmbeddedData for FallbackSceneConfig {
    const NAME: &'static str = "fallback scene lighting (assets/config/lighting.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        LIGHTING_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        let light = &self.fallback_light;
        for channel in light.color.iter().chain(&self.fallback_level.color) {
            check_unit(&mut errors, "colour channel", *channel);
        }
        check_non_negative(&mut errors, "fallback_light.intensity_lm", light.intensity_lm);
        check_positive(&mut errors, "fallback_light.range_m", light.range_m);
        check_positive(&mut errors, "fallback_level.floor_half_size_m", self.fallback_level.floor_half_size_m);
        let finite = light
            .position
            .iter()
            .chain(self.fallback_level.boxes.iter().flat_map(|cube| cube.position.iter()))
            .all(|value| value.is_finite());
        if !finite {
            errors.push(WorldDataError::BadNumber { what: "positions must be finite".to_owned() });
        }
        for cube in &self.fallback_level.boxes {
            for size in cube.size_m {
                check_positive(&mut errors, "fallback_level box size_m", size);
            }
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self {
            version: Self::VERSION,
            fallback_light: FallbackLight {
                color: [1.0, 1.0, 1.0],
                intensity_lm: 1_000_000.0,
                range_m: 20.0,
                position: [0.0, 4.0, 0.0],
                shadows: true,
            },
            fallback_level: FallbackLevel { floor_half_size_m: 10.0, color: [1.0, 1.0, 1.0], boxes: Vec::new() },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_and_fallback_are_valid_and_each_rule_bites() {
        let good = FallbackSceneConfig::embedded().expect("shipped lighting.ron is valid");
        assert_eq!(good.fallback_level.boxes.len(), 2);
        assert!(FallbackSceneConfig::fallback().expect("fallback").validate().is_empty());
        let mut bad = good;
        bad.fallback_light.color[0] = 2.0;
        bad.fallback_light.range_m = 0.0;
        bad.fallback_light.position[1] = f32::NAN;
        bad.fallback_level.floor_half_size_m = -1.0;
        if let Some(cube) = bad.fallback_level.boxes.first_mut() {
            cube.size_m[0] = 0.0;
        }
        assert_eq!(bad.validate().len(), 5, "{:?}", bad.validate());
    }
}
