//! Embedded, validated tuning files of the world rules (`assets/config/*.ron`). Each follows the
//! embedded-data pattern (`sdk/world/embedded.rs`): resource on success, error resource plus a safe
//! fallback on failure, never a panic.
//!
//! - `clock.rs`: `world_clock.ron` (day length, start time, day-phase thresholds).
//! - `weather.rs`: `weather.ron` (durations, blends, targets, wetness, wind).
//! - `energy.rs`: `energy_sites.ron` (rated output, repair plans, output models).
//! - `chemistry.rs`: `recipes.ron` (items, node kinds, station kinds, recipes, gather range).

pub mod chemistry;
pub mod clock;
pub mod energy;
pub mod weather;

pub use chemistry::{ChemistryConfig, ItemAmount};
pub use clock::WorldClockConfig;
pub use energy::{EnergyConfig, OutputModel};
pub use weather::{WeatherConfig, WeatherTargets};
