//! Time and weather rules: the shared world clock (day phases, new days), the sun sample, the weather
//! state machine with its blend values, and the wind. Tuning: `world_clock.ron`, `weather.ron`; per-region
//! odds, prevailing wind and latitude from the region manifest.
//!
//! - `clock.rs`: `WorldClock` (virtual time, so pause freezes it), `DayPhaseChanged`, `NewDayStarted`.
//! - `sun.rs`: `SunSample` (elevation, azimuth, direction).
//! - `weather.rs`: `WeatherState`, `WeatherBlend`, `WeatherChanged`.
//! - `wind.rs`: `WindState`, `WindChanged` (thresholds only).
//! - `sky.rs`: the clock, moon and weather drive the sky (`SunState`, `FogBlend`); `TimeOfDayOverride` (dev).
//!
//! The clock, the weather blend, wind and sky advance only while `GameState::Playing` (pause and loading screens
//! freeze them); region arrival reacts in `AppState::InGame`. The clock in `WorldSet::Clock`, the rest in
//! `WorldSet::Weather`.
//! Values that change every frame are resources, never messages.

pub mod clock;
pub mod sky;
pub mod sun;
pub mod weather;
pub mod wind;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use clock::{ClockRate, WorldClock};
pub use sun::SunSample;
pub use weather::{WeatherBlend, WeatherState};
pub use wind::WindState;

use crate::sdk::schedule::{AppState, GameState, WorldSet};

/// World clock, sun, weather and wind.
pub struct TimeWeatherPlugin;

impl Plugin for TimeWeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldClock>()
            .init_resource::<ClockRate>()
            .init_resource::<SunSample>()
            .init_resource::<WeatherState>()
            .init_resource::<WeatherBlend>()
            .init_resource::<WindState>()
            // The sky's inputs (also created by `SkyPlugin`; here so the rules run without a renderer).
            .init_resource::<crate::sdk::sky::SunState>()
            .init_resource::<crate::sdk::sky::FogBlend>()
            .add_systems(
                Update,
                (clock::tick_clock, sun::update_sun)
                    .chain()
                    .in_set(WorldSet::Clock)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                (
                    weather::enter_region_weather,
                    (weather::advance_weather, wind::update_wind, sky::drive_sky).run_if(in_state(GameState::Playing)),
                )
                    .chain()
                    .in_set(WorldSet::Weather)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), clock::stop_clock);
    }
}
