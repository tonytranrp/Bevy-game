//! The weather state machine and its smooth blend values.
//!
//! - Which weather comes next: a weighted draw from the current region's odds (manifest). Drawing the same
//!   kind again just extends it (no `WeatherChanged`), so the odds hold.
//! - How long it lasts: uniform in `[min_duration_secs, max_duration_secs]` of the drawn kind (`weather.ron`).
//! - Draws are counter-based on the weather seed (`sdk/world/random.rs`): the same seed gives the same
//!   weather, and a save only keeps the seed and the roll count.
//! - Time is the world clock's `elapsed_secs`, so pausing freezes the weather too. A frame spanning several
//!   changes plays each one in order (one `WeatherChanged` each).
//! - [`WeatherBlend`] eases (smoothstep) from the values at the moment of a change to the new kind's targets
//!   over its `blend_secs`: always continuous. Wetness rises with rain and dries without it.
//! - Entering a region: the weather belongs to a region. Entering another region draws its weather at once
//!   and snaps the blend (a new place); re-entering the same region keeps the weather.

use bevy::prelude::*;

use crate::events::messages::world::{RegionEntered, WeatherChanged};
use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::{WeatherConfig, WeatherTargets};
use crate::sdk::world::manifest::WeatherOdds;
use crate::sdk::world::random::{Stream, draw_unit};
use crate::sdk::world::{RegionId, WeatherKind};
use crate::utils::math::cast::f64_to_f32;

use super::clock::WorldClock;

/// Duration used for a kind without tuning (cannot happen with a validated file; keeps loops finite).
const MISSING_TUNING_SECS: f64 = 60.0;
/// Most weather ends played by one [`WeatherState::advance_to`] (a safety bound, not tuning: a validated save
/// needs a handful). Beyond it the missed weathers are skipped and the next one starts now.
pub const MAX_ROLLS_PER_ADVANCE: usize = 10_000;

/// The weather machine.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct WeatherState {
    /// Seed of every draw.
    pub seed: u64,
    /// Draws used so far (the next draw's index).
    pub rolls: u64,
    pub current: WeatherKind,
    /// The region this weather belongs to (`None` before the first region).
    pub region: Option<RegionId>,
    /// Clock `elapsed_secs` at which the current weather ends.
    pub ends_at_secs: f64,
    /// Blend start values (the blended values at the last change).
    pub blend_from: WeatherTargets,
    /// Clock `elapsed_secs` the blend started.
    pub blend_started_secs: f64,
}

/// Smoothly blended weather values (per frame; read by sky, rain, energy and sound).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct WeatherBlend {
    /// 0..=1 sky covered.
    pub cloud_cover: f32,
    /// 0..=1 rain intensity.
    pub rain: f32,
    /// 0..=1 fog density.
    pub fog_density: f32,
    /// Base wind speed (m/s) before gusts and variation (`WindState` has the live wind).
    pub wind_mps: f32,
    /// 0..=1 surface wetness (lags the rain).
    pub wetness: f32,
}

impl Default for WeatherBlend {
    fn default() -> Self {
        Self { cloud_cover: 0.0, rain: 0.0, fog_density: 0.0, wind_mps: 0.0, wetness: 0.0 }
    }
}

impl FromWorld for WeatherState {
    fn from_world(world: &mut World) -> Self {
        let seed = world.get_resource::<WeatherConfig>().map_or(0, |config| config.seed);
        Self::new_game(seed)
    }
}

impl WeatherState {
    /// A new game's weather: clear until the first region draws its own.
    pub fn new_game(seed: u64) -> Self {
        let calm = WeatherTargets { cloud_cover: 0.0, rain: 0.0, fog_density: 0.0, wind_mps: 0.0 };
        Self {
            seed,
            rolls: 0,
            current: WeatherKind::Clear,
            region: None,
            ends_at_secs: 0.0,
            blend_from: calm,
            blend_started_secs: 0.0,
        }
    }

    /// Draws the next weather (kind and duration) from `odds`, starting at `at_secs`, and returns the new
    /// kind. Advances the roll counter by one.
    pub fn roll(&mut self, odds: &WeatherOdds, config: &WeatherConfig, at_secs: f64) -> WeatherKind {
        let index = self.rolls;
        self.rolls = self.rolls.wrapping_add(1);
        let kind = pick_weighted(odds, draw_unit(self.seed, Stream::WeatherKind, index)).unwrap_or(self.current);
        // Every kind has tuning (validated; the fallback lists them all). The guard only keeps the loop finite.
        let (min, max) = config.kind(kind).map_or((MISSING_TUNING_SECS, MISSING_TUNING_SECS), |tuning| {
            (f64::from(tuning.min_duration_secs), f64::from(tuning.max_duration_secs))
        });
        let duration = min + (max - min) * draw_unit(self.seed, Stream::WeatherDuration, index);
        self.current = kind;
        self.ends_at_secs = at_secs + duration.max(f64::MIN_POSITIVE);
        kind
    }

    /// The blended values at clock time `at_secs` (no wetness).
    pub fn blended_at(&self, at_secs: f64, config: &WeatherConfig) -> WeatherTargets {
        let Some(tuning) = config.kind(self.current) else {
            return self.blend_from;
        };
        let blend = f64::from(tuning.blend_secs);
        let t = if blend <= 0.0 { 1.0 } else { ((at_secs - self.blend_started_secs) / blend).clamp(0.0, 1.0) };
        let s = f64_to_f32(t * t * (3.0 - 2.0 * t));
        let mix = |from: f32, to: f32| from + (to - from) * s;
        let (from, to) = (self.blend_from, tuning.targets);
        WeatherTargets {
            cloud_cover: mix(from.cloud_cover, to.cloud_cover),
            rain: mix(from.rain, to.rain),
            fog_density: mix(from.fog_density, to.fog_density),
            wind_mps: mix(from.wind_mps, to.wind_mps),
        }
    }

    /// Plays every weather end up to `now`, in order. Returns each change `(from, to)`. Bounded: after
    /// [`MAX_ROLLS_PER_ADVANCE`] ends (only reachable with absurd times) the rest is skipped and one weather is
    /// drawn from `now`; if `now` is so large that a duration no longer moves it, the weather stays as it is.
    pub fn advance_to(
        &mut self,
        now: f64,
        odds: &WeatherOdds,
        config: &WeatherConfig,
    ) -> Vec<(WeatherKind, WeatherKind)> {
        let mut changes = Vec::new();
        let mut ends_played = 0usize;
        while self.ends_at_secs <= now {
            ends_played += 1;
            if ends_played > MAX_ROLLS_PER_ADVANCE {
                warn!("weather: {} s behind the clock, skipping ahead", now - self.ends_at_secs);
                let from = self.current;
                let snapshot = self.blended_at(now, config);
                let to = self.roll(odds, config, now);
                if to != from {
                    self.blend_from = snapshot;
                    self.blend_started_secs = now;
                    changes.push((from, to));
                }
                if self.ends_at_secs <= now {
                    self.ends_at_secs = f64::INFINITY;
                }
                break;
            }
            let at = self.ends_at_secs;
            let snapshot = self.blended_at(at, config);
            let from = self.current;
            let to = self.roll(odds, config, at);
            if to != from {
                self.blend_from = snapshot;
                self.blend_started_secs = at;
                changes.push((from, to));
            }
        }
        changes
    }
}

/// The kind at cumulative weight `unit * total` (kinds in their fixed order). `None` when no kind has weight.
pub fn pick_weighted(odds: &WeatherOdds, unit: f64) -> Option<WeatherKind> {
    let weights: Vec<(WeatherKind, f64)> = WeatherKind::ALL
        .into_iter()
        .map(|kind| (kind, f64::from(odds.weight(kind).max(0.0))))
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    let total: f64 = weights.iter().map(|(_, weight)| weight).sum();
    if !(total.is_finite() && total > 0.0) {
        return None;
    }
    let mut target = unit.clamp(0.0, 1.0) * total;
    for (kind, weight) in &weights {
        if target < *weight {
            return Some(*kind);
        }
        target -= weight;
    }
    weights.last().map(|(kind, _)| *kind)
}

/// Wetness after `secs` of `rain` (0..=1).
pub fn wetness_after(wetness: f32, rain: f32, secs: f32, config: &WeatherConfig) -> f32 {
    let rate = rain * config.wetness.wetting_per_sec - (1.0 - rain) * config.wetness.drying_per_sec;
    (wetness + rate * secs).clamp(0.0, 1.0)
}

/// On `RegionEntered`: a new region draws its weather now and snaps the blend; the same region keeps it.
pub(super) fn enter_region_weather(
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
    clock: Res<WorldClock>,
    config: Res<WeatherConfig>,
    mut state: ResMut<WeatherState>,
    mut blend: ResMut<WeatherBlend>,
    mut changed: MessageWriter<WeatherChanged>,
) {
    let Some(region) = entered.read().last().map(|entered| entered.region.clone()) else {
        return;
    };
    let Some(visit) = current.visit() else {
        return;
    };
    let now = clock.elapsed_secs;
    if state.region.as_ref() != Some(&region) {
        let from = state.current;
        let to = state.roll(&visit.manifest.weather, &config, now);
        state.region = Some(region);
        if to != from {
            changed.write(WeatherChanged { from, to });
        }
        // A new place: no blend from the old region's sky.
        let targets = config.kind(to).map_or(state.blend_from, |tuning| tuning.targets);
        state.blend_from = targets;
        state.blend_started_secs = now;
        blend.wetness = targets.rain;
    }
    let values = state.blended_at(now, &config);
    let wetness = blend.wetness;
    set_blend(&mut blend, values, wetness);
}

/// `WorldSet::Weather`: plays weather ends, updates the blend and the wetness.
pub(super) fn advance_weather(
    current: Res<CurrentRegion>,
    clock: Res<WorldClock>,
    config: Res<WeatherConfig>,
    mut state: ResMut<WeatherState>,
    mut blend: ResMut<WeatherBlend>,
    mut changed: MessageWriter<WeatherChanged>,
) {
    let Some(visit) = current.visit() else {
        return;
    };
    let now = clock.elapsed_secs;
    for (from, to) in state.advance_to(now, &visit.manifest.weather, &config) {
        changed.write(WeatherChanged { from, to });
    }
    let values = state.blended_at(now, &config);
    let wetness = wetness_after(blend.wetness, values.rain, f64_to_f32(clock.delta_secs), &config);
    set_blend(&mut blend, values, wetness);
}

/// Writes the blend only when a value changed (keeps change detection meaningful).
fn set_blend(blend: &mut ResMut<WeatherBlend>, values: WeatherTargets, wetness: f32) {
    let next = WeatherBlend {
        cloud_cover: values.cloud_cover,
        rain: values.rain,
        fog_density: values.fog_density,
        wind_mps: values.wind_mps,
        wetness,
    };
    if **blend != next {
        **blend = next;
    }
}
