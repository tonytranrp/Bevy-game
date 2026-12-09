//! World clock tuning, from `assets/config/world_clock.ron` (embedded): day length, the time a new game
//! starts at, the day-phase thresholds, the calendar day for the sun path and the moon's cycle. Rules live in
//! `logic/time_weather/clock.rs`. Fallback: a 40-minute day starting at noon.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::kinds::DayPhase;
use crate::sdk::world::validate::WorldDataError;

const CLOCK_RON: &str = include_str!("../../../../assets/config/world_clock.ron");

/// Days in the sun-path calendar.
pub const DAYS_PER_YEAR: u32 = 365;

/// World clock tuning.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct WorldClockConfig {
    /// Schema version (1).
    pub version: u32,
    /// Game (virtual) seconds per in-game day.
    pub day_length_secs: f64,
    /// Day fraction a new game starts at (0 = midnight, 0.5 = noon).
    pub start_fraction: f64,
    /// Calendar day (0..365) of day 0, for the sun's declination.
    pub start_day_of_year: u32,
    /// Where each phase begins (day fractions, strictly increasing: dawn < day < dusk < night).
    pub phases: PhaseThresholds,
    /// The moon's cycle.
    pub moon: MoonTuning,
}

/// The moon's cycle (`logic/time_weather/sky.rs`): its age is `(days since the new game + start_age_days)`
/// modulo `synodic_days`; age 0 = new moon (rises with the sun), half a cycle = full moon (opposite the sun).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct MoonTuning {
    /// Days from one new moon to the next (> 0; the real month is 29.53).
    pub synodic_days: f64,
    /// The moon's age on day 0 (days, `0..synodic_days`).
    pub start_age_days: f64,
}

/// Day fractions at which the phases begin. Night runs from `night` over midnight to `dawn`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PhaseThresholds {
    pub dawn: f64,
    pub day: f64,
    pub dusk: f64,
    pub night: f64,
}

impl PhaseThresholds {
    /// `(start fraction, phase)` in day order.
    pub fn starts(&self) -> [(f64, DayPhase); 4] {
        [
            (self.dawn, DayPhase::Dawn),
            (self.day, DayPhase::Day),
            (self.dusk, DayPhase::Dusk),
            (self.night, DayPhase::Night),
        ]
    }

    /// The phase at day fraction `fraction` (0..1).
    pub fn phase_at(&self, fraction: f64) -> DayPhase {
        self.starts()
            .iter()
            .rev()
            .find(|(start, _)| fraction >= *start)
            .map_or(DayPhase::Night, |(_, phase)| *phase)
    }
}

impl EmbeddedData for WorldClockConfig {
    const NAME: &'static str = "world clock config (assets/config/world_clock.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        CLOCK_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        if !(self.day_length_secs.is_finite() && self.day_length_secs > 0.0) {
            errors.push(WorldDataError::BadNumber { what: "day_length_secs".to_owned() });
        }
        if !(0.0..1.0).contains(&self.start_fraction) {
            errors.push(WorldDataError::BadNumber { what: "start_fraction".to_owned() });
        }
        if self.start_day_of_year >= DAYS_PER_YEAR {
            errors.push(WorldDataError::BadNumber { what: "start_day_of_year".to_owned() });
        }
        if !(self.moon.synodic_days.is_finite() && self.moon.synodic_days > 0.0) {
            errors.push(WorldDataError::BadNumber { what: "moon.synodic_days".to_owned() });
        }
        if !(self.moon.start_age_days.is_finite() && (0.0..self.moon.synodic_days).contains(&self.moon.start_age_days)) {
            errors.push(WorldDataError::BadNumber { what: "moon.start_age_days (0..synodic_days)".to_owned() });
        }
        let starts = self.phases.starts();
        let increasing = starts.array_windows().all(|[(earlier, _), (later, _)]| earlier < later);
        let in_day = starts.iter().all(|(start, _)| (0.0..1.0).contains(start));
        if !(increasing && in_day) {
            errors.push(WorldDataError::BadNumber { what: "phases (0 <= dawn < day < dusk < night < 1)".to_owned() });
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self {
            version: Self::VERSION,
            day_length_secs: 2400.0,
            start_fraction: 0.5,
            start_day_of_year: 172,
            phases: PhaseThresholds { dawn: 0.22, day: 0.29, dusk: 0.72, night: 0.8 },
            moon: MoonTuning { synodic_days: 29.53, start_age_days: 10.0 },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_clock_parses_and_phases_cover_the_day() {
        let config = WorldClockConfig::embedded().expect("shipped world_clock.ron is valid");
        let phases = config.phases;
        assert_eq!(phases.phase_at(0.0), DayPhase::Night);
        assert_eq!(phases.phase_at(phases.dawn), DayPhase::Dawn);
        assert_eq!(phases.phase_at(phases.day), DayPhase::Day);
        assert_eq!(phases.phase_at(0.5), DayPhase::Day);
        assert_eq!(phases.phase_at(phases.dusk), DayPhase::Dusk);
        assert_eq!(phases.phase_at(phases.night), DayPhase::Night);
        assert_eq!(phases.phase_at(0.999_999), DayPhase::Night);
        let fallback = WorldClockConfig::fallback().expect("fallback");
        assert!(fallback.validate().is_empty(), "the fallback itself is valid");
    }

    #[test]
    fn validation_catches_each_failure() {
        let good = WorldClockConfig::embedded().expect("valid");
        let mut day = good.clone();
        day.day_length_secs = 0.0;
        assert!(!day.validate().is_empty());
        let mut start = good.clone();
        start.start_fraction = 1.0;
        assert!(!start.validate().is_empty());
        let mut calendar = good.clone();
        calendar.start_day_of_year = DAYS_PER_YEAR;
        assert!(!calendar.validate().is_empty());
        let mut order = good.clone();
        order.phases.day = order.phases.dusk;
        assert!(!order.validate().is_empty());
        let mut moon = good.clone();
        moon.moon.synodic_days = 0.0;
        assert!(!moon.validate().is_empty());
        let mut age = good.clone();
        age.moon.start_age_days = age.moon.synodic_days;
        assert!(!age.validate().is_empty());
        let mut nan = good.clone();
        nan.phases.night = f64::NAN;
        assert!(!nan.validate().is_empty());
        // Regression (indexing removed): equal neighbours are not increasing.
        let mut equal = good;
        equal.phases.dusk = equal.phases.night;
        assert!(!equal.validate().is_empty());
    }
}
