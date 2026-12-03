//! Which region the region loading stages load. Written by `logic::world` before a region loading screen
//! starts (first entry and travel); read by the `RegionCatalog` / `RegionManifest` collections in
//! `sdk/assets/handles/region.rs`.

use bevy::prelude::*;

use super::ids::RegionId;

/// The region the next region loading stage loads.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct RegionLoadTarget {
    pub region: RegionId,
}
