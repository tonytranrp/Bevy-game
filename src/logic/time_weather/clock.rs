//! The world clock: one clock for every region, driven by game time (`Time<Virtual>`), so pausing the
//! game freezes it. Day length, start time and phase thresholds come from `world_clock.ron`.
//!
//! Every crossing of a phase threshold sends `DayPhaseChanged` and every midnight `NewDayStarted`, exactly
//! once and in time order, even when one frame spans several crossings or days ([`WorldClock::advance`]).
//!
//! [`ClockRate`] multiplies the game time the clock (and with it the weather, respawns and jobs) advances by:
//! 1 in normal play; dev builds set it from `SENTINEL_TIME_SCALE` to watch days pass quickly.

use bevy::prelude::*;

use crate::events::messages::world::{DayPhaseChanged, NewDayStarted};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::DayPhase;
use crate::sdk::world::config::WorldClockConfig;
use crate::sdk::world::config::clock::DAYS_PER_YEAR;
use crate::utils::math::cast::{f64_to_u64_saturating, u64_to_f64};

/// The world time.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct WorldClock {
    /// Whole days since the new game.
    pub day: u64,
    /// Fraction of the current day, `[0, 1)`; 0.5 = noon.
    pub fraction: f64,
    /// Game seconds since the new game (respawns, jobs and weather count on it).
    pub elapsed_secs: f64,
    /// Game seconds the clock advanced this frame (0 while paused or out of the game).
    pub delta_secs: f64,
    /// The current part of the day.
    pub phase: DayPhase,
}

/// Game-time multiplier of the world clock (see the module doc). Non-finite or negative values count as 0.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct ClockRate(pub f64);

impl Default for ClockRate {
    fn default() -> Self {
        Self(1.0)
    }
}

/// One crossing during an advance, in time order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockCrossing {
    /// Midnight: day `day` begins.
    NewDay { day: u64 },
    /// A phase threshold on day `day`.
    Phase { phase: DayPhase, day: u64 },
}

impl WorldClock {
    /// A new game's clock.
    pub fn new_game(config: &WorldClockConfig) -> Self {
        Self {
            day: 0,
            fraction: config.start_fraction,
            elapsed_secs: 0.0,
            delta_secs: 0.0,
            phase: config.phases.phase_at(config.start_fraction),
        }
    }

    /// The calendar day (with its fraction) for the sun path.
    pub fn day_of_year(&self, config: &WorldClockConfig) -> f64 {
        let year = u64::from(DAYS_PER_YEAR);
        let day = (u64::from(config.start_day_of_year) % year + self.day % year) % year;
        u64_to_f64(day) + self.fraction
    }

    /// Days since the new game, as one number (tide cycles).
    pub fn total_days(&self) -> f64 {
        u64_to_f64(self.day) + self.fraction
    }

    /// Moves the clock forward by `secs` game seconds and returns every crossing on the way, in order.
    /// A crossing exactly at the new time counts now (and not again next frame). Non-finite or negative
    /// `secs` do nothing.
    pub fn advance(&mut self, secs: f64, config: &WorldClockConfig) -> Vec<ClockCrossing> {
        if !(secs.is_finite() && secs > 0.0) {
            self.delta_secs = 0.0;
            return Vec::new();
        }
        let start = self.fraction;
        let end = start + secs / config.day_length_secs;
        let whole_days = end.floor();
        let mut crossings = Vec::new();
        // Events at `k + t` (k = days after the current one) with start < k + t <= end.
        let mut k = 0u64;
        while u64_to_f64(k) <= whole_days {
            let base = u64_to_f64(k);
            if k > 0 && base > start && base <= end {
                crossings.push(ClockCrossing::NewDay { day: self.day.saturating_add(k) });
            }
            for (threshold, phase) in config.phases.starts() {
                let at = base + threshold;
                if at > start && at <= end {
                    crossings.push(ClockCrossing::Phase { phase, day: self.day.saturating_add(k) });
                }
            }
            k += 1;
        }
        // Saturating: a day count near `u64::MAX` (only a hand-made save; validation refuses it) stops there.
        self.day = self.day.saturating_add(f64_to_u64_saturating(whole_days));
        self.fraction = (end - whole_days).clamp(0.0, 1.0 - f64::EPSILON);
        self.elapsed_secs += secs;
        self.delta_secs = secs;
        self.phase = config.phases.phase_at(self.fraction);
        crossings
    }
}

impl FromWorld for WorldClock {
    fn from_world(world: &mut World) -> Self {
        // The config resource always exists in the game (valid file or fallback); tests may omit it.
        let config = world.get_resource::<WorldClockConfig>().cloned().or_else(WorldClockConfig::fallback);
        config.map_or(
            Self { day: 0, fraction: 0.0, elapsed_secs: 0.0, delta_secs: 0.0, phase: DayPhase::Night },
            |config| Self::new_game(&config),
        )
    }
}

/// `WorldSet::Clock`, in `AppState::InGame`: advances by the virtual (pausable) time and reports crossings.
pub(super) fn tick_clock(
    time: Res<Time<Virtual>>,
    rate: Res<ClockRate>,
    config: Res<WorldClockConfig>,
    mut clock: ResMut<WorldClock>,
    mut phases: MessageWriter<DayPhaseChanged>,
    mut days: MessageWriter<NewDayStarted>,
) {
    let scale = if rate.0.is_finite() { rate.0.max(0.0) } else { 0.0 };
    let secs = time.delta_secs_f64() * scale;
    if secs <= 0.0 {
        if clock.delta_secs != 0.0 {
            clock.delta_secs = 0.0;
        }
        return;
    }
    for crossing in clock.advance(secs, &config) {
        match crossing {
            ClockCrossing::NewDay { day } => {
                days.write(NewDayStarted { day });
            }
            ClockCrossing::Phase { phase, day } => {
                phases.write(DayPhaseChanged { phase, day });
            }
        }
    }
}

/// Leaving the game: nothing advanced this frame.
pub(super) fn stop_clock(mut clock: ResMut<WorldClock>) {
    clock.delta_secs = 0.0;
}
