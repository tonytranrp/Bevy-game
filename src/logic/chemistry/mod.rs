//! Chemistry rules: the inventory, resource nodes (gather, deplete, respawn) and refining stations
//! (timed recipe jobs). All numbers come from `assets/config/recipes.ron` (`ChemistryConfig`).
//!
//! - `inventory.rs`: `Inventory` (stack limits, reservations).
//! - `nodes.rs`: `ResourceNode`, `NodeLedger`, spawning per region, respawn.
//! - `gather.rs`: the `GatherRequested` handler.
//! - `refine.rs`: `RefineStation`, `RefineJobs`, the `RefineRequested` handler, job completion.
//!
//! Order handlers run in every state (an order always gets an answer); the clock-driven systems run in
//! `AppState::InGame`, in `WorldSet::Chemistry`.

mod gather;
pub mod inventory;
pub mod nodes;
pub mod refine;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use inventory::Inventory;
pub use nodes::NodeLedger;
pub use refine::{RefineJob, RefineJobs};

use crate::sdk::schedule::{AppState, WorldSet};

/// Gathering and refining.
pub struct ChemistryPlugin;

impl Plugin for ChemistryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .init_resource::<NodeLedger>()
            .init_resource::<RefineJobs>()
            .add_systems(
                Update,
                (
                    (nodes::spawn_region_nodes, refine::spawn_region_stations),
                    (gather::handle_gather_requests, refine::handle_refine_requests).chain(),
                    (nodes::respawn_nodes, refine::complete_refine_jobs).run_if(in_state(AppState::InGame)),
                )
                    .chain()
                    .in_set(WorldSet::Chemistry),
            );
    }
}
