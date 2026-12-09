//! Weather and wind tuning, from `assets/config/weather.ron` (embedded): per weather kind how long it
//! lasts, how fast the world blends into it and what it looks like (targets); wetness rates; wind noise
//! and the speed thresholds that are reported; how the blended weather drives the sky (fog, sun dimming). Odds per region are in each region manifest. Rules live in
//! `logic/time_weather`. Fallback: every kind lasts 10-20 min with neutral targets.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::kinds::WeatherKind;
use crate::sdk::world::validate::{WorldDataError, check_non_negative, check_positive, check_unit};

const WEATHER_RON: &str = include_str!("../../../../assets/config/weather.ron");

/// Weather and wind tuning.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct WeatherConfig {
    /// Schema version (1).
    pub version: u32,
    /// Seed of a new game's weather (a save keeps its own).
    pub seed: u64,
    /// One entry per weather kind.
    pub kinds: Vec<WeatherTuning>,
    pub wetness: WetnessTuning,
    pub wind: WindTuning,
    pub sky: WeatherSkyTuning,
}

/// How the blended weather drives the sky (`logic/time_weather/sky.rs`): `FogBlend.haze =
/// cloud_cover * haze_from_cloud + rain * haze_from_rain`, `FogBlend.fog = fog_density * fog_from_density`
/// (each clamped to 0..=1), sun and moon light scaled by `1 - cloud_cover * cloud_dimming`. Every map is
/// linear, so a weather blend moves the sky monotonically.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WeatherSkyTuning {
    /// Haze per unit of cloud cover (>= 0).
    pub haze_from_cloud: f32,
    /// Haze per unit of rain (>= 0).
    pub haze_from_rain: f32,
    /// Fog per unit of fog density (>= 0).
    pub fog_from_density: f32,
    /// Light lost at full cloud cover (0..=1).
    pub cloud_dimming: f32,
}

/// One weather kind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WeatherTuning {
    pub kind: WeatherKind,
    /// Shortest stay (game seconds).
    pub min_duration_secs: f32,
    /// Longest stay (game seconds).
    pub max_duration_secs: f32,
    /// Time to blend from the previous weather's values into this kind's targets (game seconds).
    pub blend_secs: f32,
    pub targets: WeatherTargets,
}

/// What a weather kind looks like once fully blended in.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WeatherTargets {
    /// 0..=1 sky covered.
    pub cloud_cover: f32,
    /// 0..=1 rain intensity.
    pub rain: f32,
    /// 0..=1 fog density (presentation maps it to real units).
    pub fog_density: f32,
    /// Base wind speed (m/s).
    pub wind_mps: f32,
}

/// Wetness rises with rain and dries without it (both per game second, wetness 0..=1).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WetnessTuning {
    /// Wetness gained per second at full rain.
    pub wetting_per_sec: f32,
    /// Wetness lost per second when it does not rain.
    pub drying_per_sec: f32,
}

/// Wind variation around the weather's base speed, and the reported speed thresholds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WindTuning {
    /// Slow variation: +- this fraction of the base speed.
    pub speed_variation: f32,
    /// Seconds between slow-variation samples.
    pub variation_period_secs: f32,
    /// Gusts add up to this fraction of the current speed.
    pub gust_strength: f32,
    /// Seconds between gust samples.
    pub gust_period_secs: f32,
    /// The direction wanders +- this many degrees around the region's prevailing wind.
    pub direction_wander_deg: f32,
    /// Seconds between direction samples.
    pub direction_period_secs: f32,
    /// Speeds (m/s, strictly increasing) whose crossing sends `WindChanged`.
    pub thresholds_mps: Vec<f32>,
    /// A threshold counts as crossed only this far past it (m/s), so gusts at an edge do not flood.
    pub hysteresis_mps: f32,
}

impl WeatherConfig {
    /// The tuning of `kind`.
    pub fn kind(&self, kind: WeatherKind) -> Option<&WeatherTuning> {
        self.kinds.iter().find(|tuning| tuning.kind == kind)
    }
}

impl EmbeddedData for WeatherConfig {
    const NAME: &'static str = "weather config (assets/config/weather.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        WEATHER_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        for kind in WeatherKind::ALL {
            match self.kinds.iter().filter(|tuning| tuning.kind == kind).count() {
                1 => {}
                0 => errors.push(WorldDataError::Missing { what: format!("weather kind {kind:?}") }),
                _ => errors.push(WorldDataError::DuplicateId { what: "weather kind", id: format!("{kind:?}") }),
            }
        }
        for tuning in &self.kinds {
            let what = |field: &str| format!("weather {:?} {field}", tuning.kind);
            check_positive(&mut errors, &what("min_duration_secs"), tuning.min_duration_secs);
            check_positive(&mut errors, &what("max_duration_secs"), tuning.max_duration_secs);
            if tuning.min_duration_secs > tuning.max_duration_secs {
                errors.push(WorldDataError::BadNumber { what: what("min > max duration") });
            }
            check_non_negative(&mut errors, &what("blend_secs"), tuning.blend_secs);
            check_unit(&mut errors, &what("cloud_cover"), tuning.targets.cloud_cover);
            check_unit(&mut errors, &what("rain"), tuning.targets.rain);
            check_unit(&mut errors, &what("fog_density"), tuning.targets.fog_density);
            check_non_negative(&mut errors, &what("wind_mps"), tuning.targets.wind_mps);
        }
        check_non_negative(&mut errors, "wetness.wetting_per_sec", self.wetness.wetting_per_sec);
        check_non_negative(&mut errors, "wetness.drying_per_sec", self.wetness.drying_per_sec);

        let wind = &self.wind;
        check_unit(&mut errors, "wind.speed_variation", wind.speed_variation);
        check_positive(&mut errors, "wind.variation_period_secs", wind.variation_period_secs);
        check_non_negative(&mut errors, "wind.gust_strength", wind.gust_strength);
        check_positive(&mut errors, "wind.gust_period_secs", wind.gust_period_secs);
        check_non_negative(&mut errors, "wind.direction_wander_deg", wind.direction_wander_deg);
        check_positive(&mut errors, "wind.direction_period_secs", wind.direction_period_secs);
        check_non_negative(&mut errors, "wind.hysteresis_mps", wind.hysteresis_mps);
        check_non_negative(&mut errors, "sky.haze_from_cloud", self.sky.haze_from_cloud);
        check_non_negative(&mut errors, "sky.haze_from_rain", self.sky.haze_from_rain);
        check_non_negative(&mut errors, "sky.fog_from_density", self.sky.fog_from_density);
        check_unit(&mut errors, "sky.cloud_dimming", self.sky.cloud_dimming);
        let thresholds_ok = wind.thresholds_mps.first().is_some_and(|&first| first > wind.hysteresis_mps)
            && wind.thresholds_mps.iter().all(|speed| speed.is_finite() && *speed > 0.0)
            && wind.thresholds_mps.array_windows().all(|[lower, upper]| upper - lower > 2.0 * wind.hysteresis_mps);
        if !thresholds_ok {
            errors.push(WorldDataError::BadNumber {
                what: "wind.thresholds_mps (positive, increasing, gaps over 2 x hysteresis)".to_owned(),
            });
        }
        errors
    }

    fn fallback() -> Option<Self> {
        let neutral = WeatherTargets { cloud_cover: 0.3, rain: 0.0, fog_density: 0.0, wind_mps: 3.0 };
        Some(Self {
            version: Self::VERSION,
            seed: 0,
            kinds: WeatherKind::ALL
                .into_iter()
                .map(|kind| WeatherTuning {
                    kind,
                    min_duration_secs: 600.0,
                    max_duration_secs: 1200.0,
                    blend_secs: 60.0,
                    targets: neutral,
                })
                .collect(),
            wetness: WetnessTuning { wetting_per_sec: 0.0, drying_per_sec: 0.01 },
            wind: WindTuning {
                speed_variation: 0.0,
                variation_period_secs: 60.0,
                gust_strength: 0.0,
                gust_period_secs: 5.0,
                direction_wander_deg: 0.0,
                direction_period_secs: 120.0,
                thresholds_mps: vec![10.0],
                hysteresis_mps: 0.5,
            },
            sky: WeatherSkyTuning {
                haze_from_cloud: 0.5,
                haze_from_rain: 0.5,
                fog_from_density: 1.0,
                cloud_dimming: 0.5,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_weather_parses_and_fallback_is_valid() {
        let config = WeatherConfig::embedded().expect("shipped weather.ron is valid");
        for kind in WeatherKind::ALL {
            assert!(config.kind(kind).is_some());
        }
        let storm = config.kind(WeatherKind::Storm).expect("storm");
        let clear = config.kind(WeatherKind::Clear).expect("clear");
        assert!(storm.targets.rain > clear.targets.rain && storm.targets.wind_mps > clear.targets.wind_mps);
        assert!(WeatherConfig::fallback().expect("fallback").validate().is_empty());
    }

    #[test]
    fn validation_catches_each_failure() {
        let good = WeatherConfig::embedded().expect("valid");
        let mut missing = good.clone();
        missing.kinds.retain(|tuning| tuning.kind != WeatherKind::Fog);
        assert!(missing.validate().iter().any(|e| matches!(e, WorldDataError::Missing { .. })));
        let mut duplicate = good.clone();
        duplicate.kinds.push(duplicate.kinds[0].clone());
        assert!(duplicate.validate().iter().any(|e| matches!(e, WorldDataError::DuplicateId { .. })));
        let mut durations = good.clone();
        durations.kinds[0].min_duration_secs = durations.kinds[0].max_duration_secs + 1.0;
        assert!(!durations.validate().is_empty());
        let mut cover = good.clone();
        cover.kinds[0].targets.cloud_cover = 1.5;
        assert!(!cover.validate().is_empty());
        let mut thresholds = good.clone();
        thresholds.wind.thresholds_mps = vec![8.0, 5.0];
        assert!(!thresholds.validate().is_empty());
        let mut sky = good.clone();
        sky.sky.cloud_dimming = 1.5;
        sky.sky.haze_from_rain = -0.1;
        assert_eq!(sky.validate().len(), 2);
        let mut close = good.clone();
        close.wind.hysteresis_mps = 100.0;
        assert!(!close.validate().is_empty());
        // Regression (indexing removed): an empty or one-entry list is checked, never indexed.
        let mut empty = good.clone();
        empty.wind.thresholds_mps.clear();
        assert!(!empty.validate().is_empty());
        let mut single = good;
        single.wind.thresholds_mps = vec![single.wind.hysteresis_mps + 1.0];
        assert!(single.validate().is_empty(), "{:?}", single.validate());
    }
}
