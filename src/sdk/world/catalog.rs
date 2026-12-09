//! The region catalog, from `assets/config/regions.ron` (embedded at compile time): every region, its
//! manifest, how it is unlocked and where travel arrives; plus the start region and the arrival tuning
//! (how the player is put on the ground, `logic/world/placement.rs`).
//!
//! Needed before any asset is loaded (travel rules check it), so it is embedded like the loading plan.
//! Invalid file -> [`DataError<RegionCatalog>`](crate::sdk::assets::embedded::DataError) and no catalog: travel is
//! refused and the region loading stage blocks with the error (the safe fallback is "no regions").

use bevy::prelude::*;
use serde::Deserialize;

use super::ids::{RegionId, SiteId, TeleportPointId};
use super::validate::{WorldDataError, validate_catalog};
use crate::sdk::assets::embedded::EmbeddedData;

const CATALOG_RON: &str = include_str!("../../../assets/config/regions.ron");

/// Every region of the world.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct RegionCatalog {
    /// Schema version (1).
    pub version: u32,
    /// Where a new game starts. Must be unlocked from the start (`unlock: Always`).
    pub start_region: RegionId,
    /// The regions, in teleport-device list order.
    pub regions: Vec<RegionEntry>,
    /// How arrivals put the player on the ground.
    pub arrival: ArrivalTuning,
}

/// How an arrival (region entry, local teleport, save load) puts the player on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ArrivalTuning {
    /// Height above the ground the player is placed at (m, 0..=5): the manifest heights are estimates, so
    /// arrivals snap to the real ground under the point plus this gap.
    pub ground_clearance_m: f32,
    /// Real seconds an arrival waits for the region ground's collider before placing the player anyway
    /// (unsnapped, with a warning). Keeps a broken terrain from holding the player forever.
    pub ground_wait_secs: f32,
}

/// One region as listed in the catalog.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RegionEntry {
    /// Stable id (also the manifest's `id`).
    pub id: RegionId,
    /// Name shown in the teleport device and the loading headline. Printable ASCII (default font).
    pub display_name: String,
    /// Manifest path relative to `assets/`, e.g. `Regions/VerdantValley/region.ron`.
    pub manifest: String,
    /// When the region appears unlocked in the teleport device.
    pub unlock: UnlockRequirement,
    /// Where travel to this region arrives by default. Must be a teleport point of the manifest that is
    /// `unlocked_by_default`.
    pub entry_point: TeleportPointId,
}

/// What unlocks a region.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum UnlockRequirement {
    /// Unlocked from the start.
    Always,
    /// Unlocked when this energy site is powered on (the design's progression rule).
    SitePowered(SiteId),
    /// Unlocked together with another region.
    RegionUnlocked(RegionId),
}

impl RegionCatalog {
    /// The entry of `region`, if listed.
    pub fn region(&self, region: &RegionId) -> Option<&RegionEntry> {
        self.regions.iter().find(|entry| entry.id == *region)
    }
}

impl EmbeddedData for RegionCatalog {
    const NAME: &'static str = "region catalog (assets/config/regions.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        CATALOG_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        validate_catalog(self)
    }

    fn fallback() -> Option<Self> {
        None
    }
}
