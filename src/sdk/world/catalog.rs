//! The region catalog, from `assets/config/regions.ron` (embedded at compile time): every region, its
//! manifest, how it is unlocked and where travel arrives; plus the start region.
//!
//! Needed before any asset is loaded (travel rules check it), so it is embedded like the loading plan.
//! Invalid file -> [`DataError<RegionCatalog>`](super::embedded::DataError) and no catalog: travel is
//! refused and the region loading stage blocks with the error (the safe fallback is "no regions").

use bevy::prelude::*;
use serde::Deserialize;

use super::embedded::EmbeddedData;
use super::ids::{RegionId, SiteId, TeleportPointId};
use super::validate::{WorldDataError, validate_catalog};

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
