//! The world clock and the weather drive the sky: [`drive_sky`] writes the sky's inputs (`sdk::sky::SunState`
//! and `sdk::sky::FogBlend`) from [`SunSample`], the moon cycle and [`WeatherBlend`], only when a value
//! changed.
//!
//! - Sun: elevation and azimuth of `SunSample` (clock time of day, calendar day, region latitude).
//! - Moon: its age in the cycle (`world_clock.ron` `moon`) gives the phase (0 new .. 1 full) and how far it
//!   trails the sun (a full moon is opposite it). Its path uses the sun's declination of the day: close enough
//!   for a game sky, not an ephemeris.
//! - Weather: cloud cover dims sun and moon; cloud and rain add haze, fog density adds fog (`weather.ron` `sky`,
//!   linear maps, so a weather blend moves the sky monotonically).
//!
//! Precedence: a [`TimeOfDayOverride`] (dev `SENTINEL_TIME_OF_DAY`) beats the clock's time of day for the sun,
//! the moon and `SunSample` (solar sites agree with the sky); the clock keeps running underneath, and weather
//! still drives fog and dimming. Without an override the clock drives everything.

use std::f64::consts::TAU;

use bevy::prelude::*;

use crate::logic::world::CurrentRegion;
use crate::sdk::sky::{FogBlend, MoonState, SunState};
use crate::sdk::world::config::{MoonTuning, WeatherConfig, WeatherSkyTuning, WorldClockConfig};
use crate::utils::math::cast::f64_to_f32;
use crate::utils::math::sun_position::sun_position;

use super::clock::WorldClock;
use super::sun::SunSample;
use super::weather::WeatherBlend;

/// Dev / debug: freeze the time of day the sky shows (hours, 0..24, wrapped). See the module doc.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct TimeOfDayOverride {
    pub hours: f32,
}

impl TimeOfDayOverride {
    /// The day fraction (0..1) of the hours.
    pub fn fraction(self) -> f64 {
        (f64::from(self.hours) / 24.0).rem_euclid(1.0)
    }
}

/// Pure: the moon's age as a fraction of its cycle (0 = new, 0.5 = full) after `total_days`.
pub fn moon_age(total_days: f64, tuning: &MoonTuning) -> f64 {
    if !(total_days.is_finite() && tuning.synodic_days > 0.0) {
        return 0.0;
    }
    ((total_days + tuning.start_age_days) / tuning.synodic_days).rem_euclid(1.0)
}

/// Pure: the moon for an `age` (cycle fraction) at day fraction `fraction` of `day_of_year`, seen from
/// `latitude_deg`.
pub fn moon_state(age: f64, fraction: f64, day_of_year: f64, latitude_deg: f64) -> MoonState {
    let phase = 0.5 * (1.0 - (TAU * age).cos());
    // The moon trails the sun by its age: new = with the sun, full = half a day behind (opposite).
    let position = sun_position((fraction - age).rem_euclid(1.0), day_of_year, latitude_deg);
    MoonState {
        elevation_deg: position.elevation.to_degrees(),
        azimuth_deg: position.azimuth.to_degrees(),
        phase: f64_to_f32(phase).clamp(0.0, 1.0),
    }
}

/// Pure: the fog mix for a weather blend.
pub fn fog_blend(blend: &WeatherBlend, tuning: &WeatherSkyTuning) -> FogBlend {
    let unit = |value: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    FogBlend {
        haze: unit(blend.cloud_cover * tuning.haze_from_cloud + blend.rain * tuning.haze_from_rain),
        fog: unit(blend.fog_density * tuning.fog_from_density),
    }
}

/// Pure: how much of the sun and moon light reaches the ground under `cloud_cover`.
pub fn illuminance_scale(cloud_cover: f32, tuning: &WeatherSkyTuning) -> f32 {
    let cover = if cloud_cover.is_finite() { cloud_cover.clamp(0.0, 1.0) } else { 0.0 };
    (1.0 - cover * tuning.cloud_dimming).clamp(0.0, 1.0)
}

/// Pure: the sky input from the sun sample, the moon and the weather.
pub fn sun_state(sun: &SunSample, moon: MoonState, blend: &WeatherBlend, tuning: &WeatherSkyTuning) -> SunState {
    SunState {
        elevation_deg: sun.elevation.to_degrees(),
        azimuth_deg: sun.azimuth.to_degrees(),
        illuminance_scale: illuminance_scale(blend.cloud_cover, tuning),
        moon,
    }
}

/// The world inputs [`drive_sky`] reads.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct SkyInputs<'w> {
    current: Res<'w, CurrentRegion>,
    clock: Res<'w, WorldClock>,
    clock_config: Res<'w, WorldClockConfig>,
    weather: Res<'w, WeatherConfig>,
    sun: Res<'w, SunSample>,
    blend: Res<'w, WeatherBlend>,
    time_override: Option<Res<'w, TimeOfDayOverride>>,
}

/// `WorldSet::Weather`, last: writes `SunState` and `FogBlend` (only on change). Needs a region (its latitude).
pub(super) fn drive_sky(inputs: SkyInputs, mut state: ResMut<SunState>, mut fog: ResMut<FogBlend>) {
    let Some(visit) = inputs.current.visit() else {
        return;
    };
    let fraction = inputs.time_override.as_deref().map_or(inputs.clock.fraction, |frozen| frozen.fraction());
    let age = moon_age(inputs.clock.total_days(), &inputs.clock_config.moon);
    let moon = moon_state(
        age,
        fraction,
        inputs.clock.day_of_year(&inputs.clock_config),
        f64::from(visit.manifest.sky.latitude_deg),
    );
    let next = sun_state(&inputs.sun, moon, &inputs.blend, &inputs.weather.sky);
    if *state != next {
        *state = next;
    }
    let next_fog = fog_blend(&inputs.blend, &inputs.weather.sky);
    if *fog != next_fog {
        *fog = next_fog;
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::logic::world::test_support::{enter_region, test_region, world_app};
    use crate::sdk::assets::embedded::EmbeddedData;
    use crate::utils::testing::assert_exact_eq;

    const DEG_TOLERANCE: f32 = 0.05;

    fn tuning() -> WeatherSkyTuning {
        WeatherConfig::embedded().expect("weather").sky
    }

    #[test]
    fn moon_cycle_phase_and_position() {
        let moon = MoonTuning { synodic_days: 30.0, start_age_days: 0.0 };
        assert_exact_eq!(moon_age(0.0, &moon), 0.0);
        assert!((moon_age(15.0, &moon) - 0.5).abs() < 1e-12);
        assert!((moon_age(45.0, &moon) - 0.5).abs() < 1e-12, "wraps");
        assert_exact_eq!(moon_age(f64::NAN, &moon), 0.0);

        let new = moon_state(0.0, 0.5, 172.0, 47.0);
        let sun = sun_position(0.5, 172.0, 47.0);
        assert!(new.phase.abs() < 1e-6, "new moon is dark");
        assert!((new.elevation_deg - sun.elevation.to_degrees()).abs() < 1e-3, "and rides with the sun");
        let full = moon_state(0.5, 0.0, 172.0, 47.0);
        assert!((full.phase - 1.0).abs() < 1e-6);
        assert!(
            (full.elevation_deg - sun.elevation.to_degrees()).abs() < 1e-3,
            "a full moon at midnight is where the noon sun was"
        );
    }

    #[test]
    fn weather_dims_and_fogs_the_sky() {
        let tuning = tuning();
        let clear = WeatherBlend::default();
        assert_eq!(fog_blend(&clear, &tuning), FogBlend { haze: 0.0, fog: 0.0 });
        assert_exact_eq!(illuminance_scale(0.0, &tuning), 1.0);
        let storm = WeatherBlend { cloud_cover: 1.0, rain: 1.0, fog_density: 1.0, wind_mps: 16.0, wetness: 1.0 };
        let fog = fog_blend(&storm, &tuning);
        assert!(fog.haze > 0.0 && fog.haze <= 1.0 && fog.fog > 0.0 && fog.fog <= 1.0, "{fog:?}");
        assert!((illuminance_scale(1.0, &tuning) - (1.0 - tuning.cloud_dimming)).abs() < 1e-6);
        assert_exact_eq!(illuminance_scale(f32::NAN, &tuning), 1.0);
        let wild = WeatherBlend { cloud_cover: f32::NAN, rain: 50.0, fog_density: -3.0, ..storm };
        let fog = fog_blend(&wild, &tuning);
        assert!((0.0..=1.0).contains(&fog.haze) && (0.0..=1.0).contains(&fog.fog), "{fog:?}");
    }

    /// The sky at the clock's time of day equals the sun maths for the region's latitude.
    #[test]
    fn the_clock_drives_the_sky_and_the_override_wins() {
        let mut app = world_app();
        app.update();
        enter_region(&mut app, test_region(), "test_spawn");
        let latitude = f64::from(test_region().sky.latitude_deg);
        let config = app.world().resource::<WorldClockConfig>().clone();
        let dusk = config.phases.dusk;
        for fraction in [0.5, dusk, 0.0] {
            app.world_mut().resource_mut::<WorldClock>().fraction = fraction;
            app.update();
            let clock = app.world().resource::<WorldClock>().clone();
            let expected = sun_position(clock.fraction, clock.day_of_year(&config), latitude);
            let state = *app.world().resource::<SunState>();
            assert!(
                (state.elevation_deg - expected.elevation.to_degrees()).abs() < DEG_TOLERANCE,
                "{fraction}: {state:?} vs {expected:?}"
            );
            assert!((state.azimuth_deg - expected.azimuth.to_degrees()).abs() < DEG_TOLERANCE, "{fraction}");
            let sample = *app.world().resource::<SunSample>();
            assert!((sample.elevation - expected.elevation).abs() < 1e-3);
        }
        let midnight = *app.world().resource::<SunState>();
        assert!(midnight.elevation_deg < 0.0, "night at midnight");

        app.world_mut().insert_resource(TimeOfDayOverride { hours: 12.0 });
        app.update();
        let clock = app.world().resource::<WorldClock>().clone();
        let noon = sun_position(0.5, clock.day_of_year(&config), latitude);
        let state = *app.world().resource::<SunState>();
        assert!(clock.fraction < 0.1, "the clock keeps its own time");
        assert!((state.elevation_deg - noon.elevation.to_degrees()).abs() < DEG_TOLERANCE, "override wins: {state:?}");
        assert!((app.world().resource::<SunSample>().elevation - noon.elevation).abs() < 1e-3, "solar sites agree");
        let fog = *app.world().resource::<FogBlend>();
        let blend = *app.world().resource::<WeatherBlend>();
        assert_eq!(fog, fog_blend(&blend, &tuning()), "weather still drives the fog");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]
        /// Random weather sequences (real machine, real odds): the fog mix stays in 0..=1 and moves in one direction
        /// inside each blend (between two weather changes).
        #[test]
        fn weather_changes_move_the_fog_monotonically(seed in any::<u64>()) {
            let config = WeatherConfig::embedded().expect("weather");
            let odds = test_region().weather;
            let mut state = super::super::weather::WeatherState::new_game(seed);
            state.roll(&odds, &config, 0.0);
            let mut previous = fog_blend(&blend_of(&state, 0.0, &config), &config.sky);
            let mut direction = [0.0f32; 2];
            let mut changes = 0;
            let mut now = 0.0;
            while changes < 4 && now < 20_000.0 {
                now += 5.0;
                let changed = !state.advance_to(now, &odds, &config).is_empty();
                let fog = fog_blend(&blend_of(&state, now, &config), &config.sky);
                prop_assert!((0.0..=1.0).contains(&fog.haze) && (0.0..=1.0).contains(&fog.fog), "{fog:?}");
                if changed {
                    // A new blend starts inside this step: its direction is set by the next steps.
                    changes += 1;
                    direction = [0.0; 2];
                    previous = fog;
                    continue;
                }
                for (slot, delta) in direction.iter_mut().zip([fog.haze - previous.haze, fog.fog - previous.fog]) {
                    if delta.abs() > 1e-6 {
                        prop_assert!(*slot * delta >= 0.0, "fog turned around inside one blend at {now}");
                        *slot = delta.signum();
                    }
                }
                previous = fog;
            }
        }
    }

    fn blend_of(state: &super::super::weather::WeatherState, now: f64, config: &WeatherConfig) -> WeatherBlend {
        let values = state.blended_at(now, config);
        WeatherBlend {
            cloud_cover: values.cloud_cover,
            rain: values.rain,
            fog_density: values.fog_density,
            wind_mps: values.wind_mps,
            wetness: 0.0,
        }
    }
}
