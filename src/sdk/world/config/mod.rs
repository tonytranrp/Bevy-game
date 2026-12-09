//! Embedded, validated tuning files of the world rules (`assets/config/*.ron`). Each follows the
//! embedded-data pattern (`sdk/assets/embedded.rs`): resource on success, error resource plus a safe
//! fallback on failure, never a panic.
//!
//! - `clock.rs`: `world_clock.ron` (day length, start time, day-phase thresholds, moon cycle).
//! - `weather.rs`: `weather.ron` (durations, blends, targets, wetness, wind, sky mapping).
//! - `energy.rs`: `energy_sites.ron` (rated output, repair plans, output models).
//! - `lighting.rs`: `lighting.ron` (the no-region fallback scene's light, floor and boxes).
//! - `visuals.rs`: `region_visuals.ron` (placeholder looks, pad sensor, placeholder ground, toasts).
//! - `chemistry.rs`: `recipes.ron` (items, node kinds, station kinds, recipes, gather range).

pub mod chemistry;
pub mod clock;
pub mod energy;
pub mod lighting;
pub mod visuals;
pub mod weather;

pub use chemistry::{ChemistryConfig, ItemAmount};
pub use clock::{MoonTuning, WorldClockConfig};
pub use energy::{EnergyConfig, OutputModel};
pub use lighting::FallbackSceneConfig;
pub use visuals::RegionVisuals;
pub use weather::{WeatherConfig, WeatherSkyTuning, WeatherTargets};
