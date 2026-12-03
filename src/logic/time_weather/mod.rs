//! Time and weather rules: the shared world clock (day phases, new days), the sun sample, the weather
//! state machine with its blend values, and the wind. Tuning: `world_clock.ron`, `weather.ron`; per-region
//! odds, prevailing wind and latitude from the region manifest.
//!
//! - `clock.rs`: `WorldClock` (virtual time, so pause freezes it), `DayPhaseChanged`, `NewDayStarted`.
//! - `sun.rs`: `SunSample` (elevation, azimuth, direction).
//! - `weather.rs`: `WeatherState`, `WeatherBlend`, `WeatherChanged`.
//! - `wind.rs`: `WindState`, `WindChanged` (thresholds only).
//!
//! Everything runs in `AppState::InGame`: the clock in `WorldSet::Clock`, the rest in `WorldSet::Weather`.
//! Values that change every frame are resources, never messages.

pub mod clock;
pub mod sun;
pub mod weather;
pub mod wind;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use clock::WorldClock;
pub use sun::SunSample;
pub use weather::{WeatherBlend, WeatherState};
pub use wind::WindState;

use crate::sdk::schedule::{AppState, WorldSet};

/// World clock, sun, weather and wind.
pub struct TimeWeatherPlugin;

impl Plugin for TimeWeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldClock>()
            .init_resource::<SunSample>()
            .init_resource::<WeatherState>()
            .init_resource::<WeatherBlend>()
            .init_resource::<WindState>()
            .add_systems(
                Update,
                (clock::tick_clock, sun::update_sun).chain().in_set(WorldSet::Clock).run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (weather::enter_region_weather, weather::advance_weather, wind::update_wind)
                    .chain()
                    .in_set(WorldSet::Weather)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), clock::stop_clock);
    }
}
