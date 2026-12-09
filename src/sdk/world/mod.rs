//! World data: stable ids, the region catalog, region manifests, the world tuning files, their validation,
//! the region scope marker and deterministic random draws. Data and validation only: the rules that use
//! them live in `logic/world`, `logic/time_weather`, `logic/energy` and `logic/chemistry`.
//!
//! - `ids.rs`: id newtypes and their format rule (save-file identities).
//! - `kinds.rs`: shared enums (day phase, weather kind, site kind and state).
//! - `catalog.rs`: `assets/config/regions.ron` (embedded).
//! - `manifest.rs`: `assets/Regions/<Region>/region.ron` (loaded as an asset by the region loading stage).
//! - `config/`: `world_clock.ron`, `weather.ron`, `energy_sites.ron`, `recipes.ron` (embedded).
//! - `validate.rs`: every rule, as a typed error list; file-existence checks kept separate.
//! - `embedded.rs`: the embedded-file pattern (resource, or error resource + fallback).
//! - `scope.rs`: `RegionScoped` and its despawn system.
//! - `ground.rs`: `RegionGround`, the marker on a region's walkable ground root.
//! - `random.rs`: counter-based draws on `bevy_prng::WyRand`.
//! - `load_target.rs`: which region the region loading stage loads.
//! - `dev_check.rs` (`dev` feature): validates the world data on disk at startup and logs problems.

pub mod catalog;
pub mod config;
#[cfg(feature = "dev")]
pub mod dev_check;
pub mod embedded;
pub mod ground;
pub mod ids;
pub mod kinds;
pub mod load_target;
pub mod manifest;
pub mod random;
pub mod scope;
pub mod validate;

use bevy::prelude::*;

pub use catalog::{RegionCatalog, RegionEntry, UnlockRequirement};
pub use ground::RegionGround;
pub use ids::{ItemId, NodeId, NodeKindId, RecipeId, RegionId, SiteId, StationId, StationKindId, TeleportPointId};
pub use kinds::{DayPhase, EnergySiteKind, SiteState, WeatherKind};
pub use load_target::RegionLoadTarget;
pub use manifest::RegionManifest;
pub use scope::RegionScoped;

/// Inserts the region catalog and the four world tuning files (each valid, or its error resource and
/// fallback). The `RegionManifest` asset loader is registered by `sdk/assets/loaders`.
pub struct WorldDataPlugin;

impl Plugin for WorldDataPlugin {
    fn build(&self, app: &mut App) {
        embedded::install::<RegionCatalog>(app);
        embedded::install::<config::WorldClockConfig>(app);
        embedded::install::<config::WeatherConfig>(app);
        embedded::install::<config::EnergyConfig>(app);
        embedded::install::<config::ChemistryConfig>(app);
        check_energy_items(app);
        #[cfg(feature = "dev")]
        app.add_systems(Startup, dev_check::check_world_data);
    }
}

/// Repair and fuel items of the energy config must exist in the chemistry config; otherwise the energy
/// config counts as invalid (logged, `DataError<EnergyConfig>` inserted; the affected repairs are refused).
fn check_energy_items(app: &mut App) {
    let (Some(energy), Some(chemistry)) =
        (app.world().get_resource::<config::EnergyConfig>(), app.world().get_resource::<config::ChemistryConfig>())
    else {
        return;
    };
    let errors = energy.check_items(chemistry);
    if !errors.is_empty() {
        let errors = validate::DataErrors(errors);
        error!("energy config names unknown items: {errors}");
        app.insert_resource(embedded::DataError::<config::EnergyConfig>::new(errors));
    }
}

#[cfg(test)]
mod tests;
