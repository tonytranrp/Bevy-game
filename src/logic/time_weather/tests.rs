//! Headless tests of the clock, sun, weather and wind rules.

use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::window::WindowFocused;

use crate::events::messages::world::{DayPhaseChanged, NewDayStarted, WeatherChanged, WindChanged};
use crate::logic::world::test_support::{drain, enter_region, test_region, world_app};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::input::CursorLock;
use crate::sdk::schedule::GameState;
use crate::sdk::world::config::{WeatherConfig, WorldClockConfig};
use crate::sdk::world::manifest::WeatherOdds;
use crate::sdk::world::{DayPhase, RegionId, WeatherKind};
use crate::utils::math::cast::f64_to_f32;
use crate::utils::testing::assert_exact_eq;

use super::clock::{ClockCrossing, WorldClock};
use super::weather::{WeatherState, pick_weighted, wetness_after};
use super::wind::{blowing_towards, wind_band};
use super::{SunSample, WeatherBlend, WindState};

fn clock_config() -> WorldClockConfig {
    let mut config = WorldClockConfig::embedded().expect("clock config");
    config.day_length_secs = 1000.0;
    config.start_fraction = 0.1;
    config.phases.dawn = 0.2;
    config.phases.day = 0.3;
    config.phases.dusk = 0.7;
    config.phases.night = 0.8;
    config
}

fn phases(crossings: &[ClockCrossing]) -> Vec<DayPhase> {
    crossings
        .iter()
        .filter_map(|crossing| match crossing {
            ClockCrossing::Phase { phase, .. } => Some(*phase),
            ClockCrossing::NewDay { .. } => None,
        })
        .collect()
}

#[test]
fn clock_crosses_each_threshold_exactly_once() {
    let config = clock_config();
    let mut clock = WorldClock::new_game(&config);
    assert_eq!(clock.phase, DayPhase::Night);

    // 0.1 -> 0.2 lands exactly on dawn: counted now...
    assert_eq!(clock.advance(100.0, &config), vec![ClockCrossing::Phase { phase: DayPhase::Dawn, day: 0 }]);
    assert_eq!(clock.phase, DayPhase::Dawn);
    // ...and not again from there.
    assert_eq!(clock.advance(50.0, &config), Vec::new());
    // Small steps through the rest of the day: each crossing once, in order, then midnight.
    let mut all = Vec::new();
    for _ in 0..170 {
        all.extend(clock.advance(5.0, &config));
    }
    assert_eq!(
        all,
        vec![
            ClockCrossing::Phase { phase: DayPhase::Day, day: 0 },
            ClockCrossing::Phase { phase: DayPhase::Dusk, day: 0 },
            ClockCrossing::Phase { phase: DayPhase::Night, day: 0 },
            ClockCrossing::NewDay { day: 1 },
        ]
    );
    assert_eq!(clock.day, 1);
    assert!((clock.fraction - 0.1).abs() < 1e-9);
    assert!((clock.elapsed_secs - 1000.0).abs() < 1e-6);

    assert!(clock.advance(f64::NAN, &config).is_empty());
    assert!(clock.advance(-5.0, &config).is_empty());
    assert_eq!(clock.day, 1, "bad deltas do nothing");
}

#[test]
fn one_huge_delta_spanning_days_reports_every_crossing_in_order() {
    let config = clock_config();
    let mut clock = WorldClock::new_game(&config);
    // 3.5 days from 0.1: ends at day 3, fraction 0.6.
    let crossings = clock.advance(3500.0, &config);
    assert_eq!((clock.day, (clock.fraction * 1000.0).round() / 1000.0), (3, 0.6));
    let days: Vec<u64> = crossings
        .iter()
        .filter_map(|crossing| match crossing {
            ClockCrossing::NewDay { day } => Some(*day),
            ClockCrossing::Phase { .. } => None,
        })
        .collect();
    assert_eq!(days, [1, 2, 3]);
    let expected_phases: Vec<DayPhase> = (0..3)
        .flat_map(|_| [DayPhase::Dawn, DayPhase::Day, DayPhase::Dusk, DayPhase::Night])
        .chain([DayPhase::Dawn, DayPhase::Day])
        .collect();
    assert_eq!(phases(&crossings), expected_phases);
    // In time order: day numbers never go back.
    let order: Vec<u64> = crossings
        .iter()
        .map(|crossing| match crossing {
            ClockCrossing::NewDay { day } | ClockCrossing::Phase { day, .. } => *day,
        })
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(clock.phase, DayPhase::Day);
}

#[test]
fn clock_runs_in_game_sends_messages_and_pause_freezes_it() {
    let mut app = world_app();
    app.add_message::<WindowFocused>().init_resource::<CursorLock>().add_plugins(crate::logic::state::StatePlugin);
    let mut config = clock_config();
    config.day_length_secs = 2.0;
    app.insert_resource(config.clone());
    app.insert_resource(WorldClock::new_game(&config));
    let mut days = MessageCursor::<NewDayStarted>::default();
    let mut phase_changes = MessageCursor::<DayPhaseChanged>::default();
    app.update();
    let before = app.world().resource::<WorldClock>().clone();
    for _ in 0..5 {
        app.update();
    }
    assert_exact_eq!(
        app.world().resource::<WorldClock>().elapsed_secs,
        before.elapsed_secs,
        "outside the game the clock stands"
    );

    enter_region(&mut app, test_region(), "test_spawn");
    let (mut new_days, mut phase_count) = (drain(&app, &mut days), drain(&app, &mut phase_changes).len());
    for _ in 0..40 {
        app.update();
        new_days.extend(drain(&app, &mut days));
        phase_count += drain(&app, &mut phase_changes).len();
    }
    // 41 frames x 0.1 s = 4.1 s of a 2 s day from 0.1: ends on day 2 at 0.15, before its dawn.
    let clock = app.world().resource::<WorldClock>().clone();
    assert!((clock.elapsed_secs - 4.1).abs() < 1e-6, "{}", clock.elapsed_secs);
    assert_eq!(new_days.iter().map(|d| d.day).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(phase_count, 8, "two full days of phases");

    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    app.update();
    let paused_at = app.world().resource::<WorldClock>().elapsed_secs;
    for _ in 0..20 {
        app.update();
    }
    assert_exact_eq!(app.world().resource::<WorldClock>().elapsed_secs, paused_at, "pause freezes the clock");
    assert!(app.world().resource::<Time<Virtual>>().is_paused());

    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Playing);
    app.update();
    app.update();
    assert!(app.world().resource::<WorldClock>().elapsed_secs > paused_at, "runs again after resume");
}

#[test]
fn sun_follows_the_clock_and_the_region_latitude() {
    let mut app = world_app();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    let config = app.world().resource::<WorldClockConfig>().clone();
    app.world_mut().resource_mut::<WorldClock>().fraction = 0.5;
    app.update();
    let noon = *app.world().resource::<SunSample>();
    assert!(noon.elevation > 0.5, "high at noon in late May at 47 N: {}", noon.elevation);
    assert!((noon.azimuth - std::f32::consts::PI).abs() < 0.05, "south");
    app.world_mut().resource_mut::<WorldClock>().fraction = 0.0;
    app.update();
    assert!(app.world().resource::<SunSample>().elevation < 0.0, "night");
    assert!(config.day_length_secs > 0.0);
}

fn odds(pairs: &[(WeatherKind, f32)]) -> WeatherOdds {
    WeatherOdds { odds: pairs.to_vec(), prevailing_wind_from_deg: 270.0 }
}

#[test]
fn weighted_pick_respects_the_odds() {
    let only_rain = odds(&[(WeatherKind::Clear, 0.0), (WeatherKind::LightRain, 2.0)]);
    for unit in [0.0, 0.3, 0.999_999, 1.0] {
        assert_eq!(pick_weighted(&only_rain, unit), Some(WeatherKind::LightRain));
    }
    let half = odds(&[(WeatherKind::Clear, 1.0), (WeatherKind::Fog, 1.0)]);
    assert_eq!(pick_weighted(&half, 0.49), Some(WeatherKind::Clear));
    assert_eq!(pick_weighted(&half, 0.51), Some(WeatherKind::Fog));
    assert_eq!(pick_weighted(&odds(&[]), 0.5), None);
}

/// Plays `secs` of weather in `step` increments; returns the sequence of (time, kind) changes.
fn play(
    state: &mut WeatherState,
    odds: &WeatherOdds,
    config: &WeatherConfig,
    secs: f64,
    step: f64,
) -> Vec<(f64, WeatherKind)> {
    let mut now = 0.0;
    let mut sequence = Vec::new();
    while now < secs {
        now += step;
        for (_, to) in state.advance_to(now, odds, config) {
            sequence.push((state.blend_started_secs, to));
        }
    }
    sequence
}

#[test]
fn weather_is_deterministic_and_durations_stay_in_bounds() {
    let config = WeatherConfig::embedded().expect("weather config");
    let all = odds(&WeatherKind::ALL.map(|kind| (kind, 1.0)));
    let day = 24.0 * 3600.0;

    let mut a = WeatherState::new_game(42);
    let mut b = WeatherState::new_game(42);
    let seq_a = play(&mut a, &all, &config, day, 1.0);
    let seq_b = play(&mut b, &all, &config, day, 37.0);
    assert!(seq_a.len() > 20, "a day has many changes ({})", seq_a.len());
    assert_eq!(seq_a, seq_b, "same seed, same weather, whatever the frame rate");
    assert_eq!(a.rolls, b.rolls);
    let mut c = WeatherState::new_game(43);
    assert_ne!(play(&mut c, &all, &config, day, 1.0), seq_a, "another seed, other weather");

    // Every stay lasts between its kind's min and max (a redraw of the same kind extends it).
    let mut state = WeatherState::new_game(7);
    for _ in 0..500 {
        let start = state.ends_at_secs;
        let kind = state.roll(&all, &config, start);
        let tuning = config.kind(kind).expect("tuning");
        let duration = state.ends_at_secs - start;
        assert!(
            duration >= f64::from(tuning.min_duration_secs) - 1e-6
                && duration <= f64::from(tuning.max_duration_secs) + 1e-6,
            "{kind:?} lasted {duration}"
        );
    }
}

#[test]
fn blend_is_continuous_and_wetness_follows_rain() {
    let config = WeatherConfig::embedded().expect("weather config");
    let all = odds(&WeatherKind::ALL.map(|kind| (kind, 1.0)));
    let mut state = WeatherState::new_game(3);
    let step = 0.5;
    let mut now = 0.0;
    let mut previous = state.blended_at(now, &config);
    let mut changes = 0;
    while now < 6.0 * 3600.0 {
        now += step;
        changes += state.advance_to(now, &all, &config).len();
        let values = state.blended_at(now, &config);
        // The steepest blend (smoothstep slope 1.5 / blend_secs) over one step, with margin.
        let min_blend = config.kinds.iter().map(|tuning| tuning.blend_secs).fold(f32::MAX, f32::min);
        let limit = 1.6 * f64_to_f32(step) / min_blend * 16.0 + 1e-4;
        for (from, to) in [
            (previous.cloud_cover, values.cloud_cover),
            (previous.rain, values.rain),
            (previous.fog_density, values.fog_density),
            (previous.wind_mps / 16.0, values.wind_mps / 16.0),
        ] {
            assert!((to - from).abs() <= limit, "jump {from} -> {to} at {now}");
        }
        previous = values;
    }
    assert!(changes > 3);

    let mut wetness = 0.0;
    for _ in 0..100 {
        wetness = wetness_after(wetness, 1.0, 1.0, &config);
    }
    assert!((wetness - 1.0).abs() < 1e-6, "soaked after 100 s of storm");
    let dried = wetness_after(wetness, 0.0, 10.0, &config);
    assert!((dried - (1.0 - 10.0 * config.wetness.drying_per_sec)).abs() < 1e-5, "dries without rain");
    assert_exact_eq!(wetness_after(0.0, 0.0, 1000.0, &config), 0.0, "never below zero");
}

#[test]
fn region_weather_and_wind_in_the_app() {
    let mut app = world_app();
    let mut changed = MessageCursor::<WeatherChanged>::default();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    let state = app.world().resource::<WeatherState>().clone();
    assert_eq!(state.region.as_ref().map(RegionId::as_str), Some("test_region"));
    assert_eq!(state.rolls, 1, "entering a region draws its weather");
    let config = app.world().resource::<WeatherConfig>().clone();
    let target = config.kind(state.current).expect("tuning").targets;
    let blend = *app.world().resource::<WeatherBlend>();
    assert_exact_eq!(blend.cloud_cover, target.cloud_cover, "a new place: no blend");

    // Many minutes of weather: changes are reported, and the wind reports only threshold crossings.
    app.world_mut().resource_mut::<Time<Virtual>>().set_max_delta(Duration::from_hours(1));
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs(30)));
    let mut wind_cursor = MessageCursor::<WindChanged>::default();
    drain(&app, &mut wind_cursor);
    drain(&app, &mut changed);
    let mut bands = vec![app.world().resource::<WindState>().band];
    let (mut reported, mut weather_changes) = (Vec::new(), Vec::new());
    for _ in 0..600 {
        app.update();
        let band = app.world().resource::<WindState>().band;
        if bands.last() != Some(&band) {
            bands.push(band);
        }
        reported.extend(drain(&app, &mut wind_cursor).iter().map(|fact| fact.band));
        weather_changes.extend(drain(&app, &mut changed));
    }
    assert_eq!(reported, bands[1..], "one WindChanged per band change, none otherwise");
    assert!(bands.len() > 1, "5 hours of weather move the wind across a threshold");
    assert!(!weather_changes.is_empty(), "5 hours bring weather changes");
    assert!(weather_changes.windows(2).all(|pair| pair[0].to == pair[1].from), "changes chain");

    // Re-entering the same region keeps its weather.
    let kept = app.world().resource::<WeatherState>().clone();
    app.world_mut()
        .resource_mut::<NextState<crate::sdk::schedule::AppState>>()
        .set(crate::sdk::schedule::AppState::MainMenu);
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    assert_eq!(app.world().resource::<WeatherState>().rolls, kept.rolls, "same region: no new draw");
}

#[test]
fn wind_bands_need_hysteresis_to_move() {
    let thresholds = [3.5, 8.0, 14.0];
    assert_eq!(wind_band(0, 3.6, &thresholds, 0.5), 0, "just above: stays");
    assert_eq!(wind_band(0, 4.0, &thresholds, 0.5), 1);
    assert_eq!(wind_band(1, 3.2, &thresholds, 0.5), 1, "just below: stays");
    assert_eq!(wind_band(1, 2.9, &thresholds, 0.5), 0);
    assert_eq!(wind_band(0, 30.0, &thresholds, 0.5), 3, "a storm jumps several bands at once");
    assert_eq!(wind_band(3, 0.0, &thresholds, 0.5), 0);
    let east = blowing_towards(270.0);
    assert!((east - Vec2::new(1.0, 0.0)).length() < 1e-5, "a west wind blows east (+x)");
    let south = blowing_towards(0.0);
    assert!((south - Vec2::new(0.0, 1.0)).length() < 1e-5, "a north wind blows south (+z)");
}

/// F7: a weather end far in the past (a hand-edited save, or f64 rounding at huge times) never hangs the frame.
#[test]
fn weather_catch_up_is_bounded() {
    let config = WeatherConfig::embedded().expect("weather config");
    let all = odds(&WeatherKind::ALL.map(|kind| (kind, 1.0)));
    let only_fog = odds(&[(WeatherKind::Fog, 1.0)]);
    for (ends_at, now, odds) in
        [(-1e300, 0.0, &all), (0.0, 1e300, &all), (-1e12, 1e12, &all), (0.0, 1e9, &all), (0.0, 1e9, &only_fog)]
    {
        let mut state = WeatherState::new_game(3);
        state.ends_at_secs = ends_at;
        let changes = state.advance_to(now, odds, &config);
        assert!(state.ends_at_secs > now, "caught up: ends {} now {now}", state.ends_at_secs);
        assert!(changes.len() <= super::weather::MAX_ROLLS_PER_ADVANCE + 1, "{}", changes.len());
    }
}

/// F7: a day count near the top of `u64` never overflows (debug builds would panic).
#[test]
fn huge_day_counts_saturate() {
    let config = clock_config();
    let mut clock = WorldClock::new_game(&config);
    clock.day = u64::MAX - 1;
    let crossings = clock.advance(config.day_length_secs * 3.5, &config);
    assert_eq!(clock.day, u64::MAX);
    assert!(!crossings.is_empty());
    let day_of_year = clock.day_of_year(&config);
    assert!(day_of_year.is_finite() && day_of_year >= 0.0);
}

/// F6: a loaded save shows its weather at once: no blend from calm skies, no drying of a wet ground.
#[test]
fn a_loaded_storm_shows_at_once() {
    use crate::logic::world::persist::{capture, restore};

    let mut app = world_app();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    let storm = app.world().resource::<WeatherConfig>().kind(WeatherKind::Storm).expect("storm tuning").targets;
    {
        let world = app.world_mut();
        let now = world.resource::<WorldClock>().elapsed_secs;
        let mut weather = world.resource_mut::<WeatherState>();
        weather.current = WeatherKind::Storm;
        weather.ends_at_secs = now + 1000.0;
        weather.blend_from = storm;
        world.resource_mut::<WeatherBlend>().wetness = 0.9;
    }
    let saved = capture(app.world());

    let mut fresh = world_app();
    fresh.update();
    restore(fresh.world_mut(), &saved);
    let blend = *fresh.world().resource::<WeatherBlend>();
    assert!((blend.rain - storm.rain).abs() < 1e-4, "right after the load: {blend:?}");
    enter_region(&mut fresh, test_region(), "test_spawn");
    let blend = *fresh.world().resource::<WeatherBlend>();
    assert!((blend.rain - storm.rain).abs() < 1e-4, "after arriving: {blend:?} vs {storm:?}");
    assert!((blend.cloud_cover - storm.cloud_cover).abs() < 1e-4, "{blend:?}");
    assert!(blend.wetness >= 0.9 - 1e-4, "the ground stays wet: {blend:?}");
}
