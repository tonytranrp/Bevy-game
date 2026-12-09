//! The live wind: the weather blend's base speed, varied by slow noise and gusts, blowing from the region's
//! prevailing direction plus a slow wander (`weather.ron`, `wind`). Deterministic from the weather seed
//! and the world clock.
//!
//! `WindChanged` is sent only when the speed crosses one of `thresholds_mps`, by more than
//! `hysteresis_mps` past it ([`wind_band`]); never per frame.

use bevy::prelude::*;

use crate::events::messages::world::WindChanged;
use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::WeatherConfig;
use crate::sdk::world::random::{Stream, value_noise};
use crate::utils::math::cast::f64_to_f32;

use super::clock::WorldClock;
use super::weather::{WeatherBlend, WeatherState};

/// The wind right now.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct WindState {
    /// Where the wind blows from (degrees clockwise from north).
    pub from_deg: f32,
    /// Unit vector the wind blows towards, in the ground plane `(x, z)` (x = east, z = south).
    pub direction: Vec2,
    /// Speed including gusts (m/s).
    pub speed_mps: f32,
    /// The gust part of `speed_mps` (m/s).
    pub gust_mps: f32,
    /// 0 = below the first threshold, 1 = between the first and second, ...
    pub band: u32,
}

impl Default for WindState {
    fn default() -> Self {
        Self { from_deg: 0.0, direction: Vec2::new(0.0, 1.0), speed_mps: 0.0, gust_mps: 0.0, band: 0 }
    }
}

/// The band of `speed` given the current `band`: moving up needs `threshold + hysteresis`, moving down
/// needs dropping below `threshold - hysteresis`. Thresholds are increasing (validated).
pub fn wind_band(band: u32, speed: f32, thresholds: &[f32], hysteresis: f32) -> u32 {
    let count = |above: &dyn Fn(f32) -> bool| {
        u32::try_from(thresholds.iter().filter(|threshold| above(**threshold)).count()).unwrap_or(u32::MAX)
    };
    let up = count(&|threshold| speed >= threshold + hysteresis);
    let down = count(&|threshold| speed > threshold - hysteresis);
    if up > band {
        up
    } else if down < band {
        down
    } else {
        band
    }
}

/// The ground-plane unit vector the wind blows towards when it blows from `from_deg`.
pub fn blowing_towards(from_deg: f32) -> Vec2 {
    let towards = (from_deg + 180.0).to_radians();
    // North = -z, east = +x, clockwise from north.
    Vec2::new(towards.sin(), -towards.cos())
}

/// The wind at clock time `now` for a base speed and prevailing direction (pure).
pub fn sample_wind(
    seed: u64,
    now: f64,
    base_mps: f32,
    prevailing_from_deg: f32,
    config: &WeatherConfig,
) -> (f32, f32, f32) {
    let tuning = &config.wind;
    let slow = 1.0
        + tuning.speed_variation
            * f64_to_f32(value_noise(seed, Stream::WindSpeed, now / f64::from(tuning.variation_period_secs)));
    let gust_noise = f64_to_f32(value_noise(seed, Stream::WindGust, now / f64::from(tuning.gust_period_secs)).max(0.0));
    let steady = (base_mps * slow).max(0.0);
    let gust = steady * tuning.gust_strength * gust_noise;
    let wander = tuning.direction_wander_deg
        * f64_to_f32(value_noise(seed, Stream::WindDirection, now / f64::from(tuning.direction_period_secs)));
    let from_deg = (prevailing_from_deg + wander).rem_euclid(360.0);
    (from_deg, steady + gust, gust)
}

/// `WorldSet::Weather`, after the weather: updates [`WindState`]; `WindChanged` on a threshold crossing.
pub(super) fn update_wind(
    current: Res<CurrentRegion>,
    clock: Res<WorldClock>,
    config: Res<WeatherConfig>,
    state: Res<WeatherState>,
    blend: Res<WeatherBlend>,
    mut wind: ResMut<WindState>,
    mut changed: MessageWriter<WindChanged>,
) {
    let Some(visit) = current.visit() else {
        return;
    };
    let (from_deg, speed_mps, gust_mps) = sample_wind(
        state.seed,
        clock.elapsed_secs,
        blend.wind_mps,
        visit.manifest.weather.prevailing_wind_from_deg,
        &config,
    );
    let band = wind_band(wind.band, speed_mps, &config.wind.thresholds_mps, config.wind.hysteresis_mps);
    if band != wind.band {
        changed.write(WindChanged { band, speed_mps });
    }
    let next = WindState { from_deg, direction: blowing_towards(from_deg), speed_mps, gust_mps, band };
    if *wind != next {
        *wind = next;
    }
}
