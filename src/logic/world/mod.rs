//! World rules: the region life cycle (first entry, travel, arrival, leaving), local teleports, region and
//! teleport-point unlocks, and the save conversion of the whole world state.
//!
//! - `current.rs`: `CurrentRegion`, `PendingRegion`, `ResumeRegion`, `TeleportPad`, the life cycle systems.
//! - `travel.rs`: the `RegionTravelRequested` and `LocalTeleportRequested` handlers.
//! - `unlocks.rs`: `UnlockState`, `PointDirectory`, unlock rules, the `RegionUnlockRequested` cheat (dev).
//! - `persist.rs`: `capture` / `restore` between the live resources and `WorldSaveV1`.
//!
//! Region-scoped gameplay entities (pads here, energy sites in `logic::energy`, nodes and stations in
//! `logic::chemistry`) are data entities spawned by logic on `RegionEntered`; the scene attaches visuals
//! to them (`On<Add<..>>`) when it presents a region.

pub mod current;
#[cfg_attr(not(test), expect(dead_code, reason = "the world part of the planned save system (storage and UI come later); round-trip tested"))]
pub mod persist;
pub mod travel;
pub mod unlocks;

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

pub use current::CurrentRegion;
pub use unlocks::{PointDirectory, UnlockState};

use crate::sdk::schedule::{AppState, WorldSet};
use crate::sdk::world::scope::despawn_region_scoped;

/// Regions, travel and unlocks.
pub struct WorldRulesPlugin;

impl Plugin for WorldRulesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentRegion>()
            .init_resource::<UnlockState>()
            .init_resource::<PointDirectory>()
            .add_systems(
                OnEnter(AppState::LoadingGame),
                (current::choose_first_region, current::announce_region_load).chain(),
            )
            .add_systems(OnEnter(AppState::LoadingRegion), current::announce_region_load)
            .add_systems(OnEnter(AppState::InGame), current::arrive_in_region)
            .add_systems(OnExit(AppState::InGame), (current::leave_region, despawn_region_scoped))
            .add_observer(unlocks::unlock_on_pad_entered)
            .add_systems(
                Update,
                (
                    unlocks::unlock_on_region_entered,
                    unlocks::unlock_on_site_powered,
                    travel::handle_local_teleports,
                    travel::handle_travel_requests,
                )
                    .chain()
                    .in_set(WorldSet::Travel),
            );
        #[cfg(feature = "dev")]
        app.add_systems(Update, unlocks::handle_unlock_requests.before(unlocks::unlock_on_site_powered).in_set(WorldSet::Travel));
    }
}
