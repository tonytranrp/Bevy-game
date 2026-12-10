//! Energy rules: the site state machine (repair, power on, refuel), output per site kind following the
//! world (rain, wind, sun, tide, fuel) and threshold reports. Tuning: `assets/config/energy_sites.ron`.
//!
//! - `model.rs`: pure output models and the reporting bands.
//! - `sites.rs`: `EnergySite`, `SiteOutput`, `SiteLedger`, the order handler, spawning, the output update.
//!
//! The order handler runs in every state (every order gets an answer); spawning reacts to arrivals; output
//! runs in `GameState::Playing` (paused, reservoirs and fuel stand still), in `WorldSet::Energy` (after the
//! clock and the weather, before travel and unlocks).

pub mod model;
pub mod sites;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use sites::{SiteLedger, SiteRecord};

use crate::sdk::schedule::{GameState, WorldSet};

/// Energy sites.
pub struct EnergyPlugin;

impl Plugin for EnergyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SiteLedger>().add_systems(
            Update,
            (
                sites::spawn_region_sites,
                sites::handle_site_requests,
                sites::update_site_outputs.run_if(in_state(GameState::Playing)),
            )
                .chain()
                .in_set(WorldSet::Energy),
        );
    }
}
