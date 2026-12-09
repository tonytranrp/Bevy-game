//! Unlocks: which regions and teleport points the teleport device offers.
//!
//! - Regions: a region with `unlock: Always` is open from the start. `SitePoweredOn` records the site and
//!   re-evaluates every requirement of the catalog until nothing changes (so `RegionUnlocked(..)` chains
//!   cascade in the same frame): each newly unlocked region sends `RegionUnlocked` once, in catalog order.
//! - Points: entering a region unlocks its `unlocked_by_default` points; `TeleportPadEntered` on a pad
//!   unlocks that pad's point. Each sends `TeleportPointUnlocked` once.
//! - `RegionUnlockRequested` (debug/cheat, `dev` feature only): unlocks the region regardless, then cascades.
//!
//! [`PointDirectory`] remembers every point of every manifest seen this session, so travel can tell an
//! unknown point from a locked one.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use crate::events::messages::energy::SitePoweredOn;
use crate::events::messages::world::{RegionEntered, RegionUnlocked, TeleportPointUnlocked};
use crate::events::triggers::world::TeleportPadEntered;
use crate::sdk::world::{RegionCatalog, RegionEntry, RegionId, SiteId, TeleportPointId, UnlockRequirement};

use super::current::{CurrentRegion, TeleportPad};

/// What is unlocked.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct UnlockState {
    /// Regions unlocked by a requirement (or a cheat). `Always` regions count as unlocked without an entry.
    pub regions: BTreeSet<RegionId>,
    /// Unlocked teleport points per region.
    pub points: BTreeMap<RegionId, BTreeSet<TeleportPointId>>,
    /// Sites powered on at least once.
    pub powered_sites: BTreeSet<SiteId>,
}

impl UnlockState {
    /// Whether the catalog entry is unlocked.
    pub fn is_region_unlocked(&self, entry: &RegionEntry) -> bool {
        entry.unlock == UnlockRequirement::Always || self.regions.contains(&entry.id)
    }

    /// Whether `point` of `region` is unlocked.
    pub fn is_point_unlocked(&self, region: &RegionId, point: &TeleportPointId) -> bool {
        self.points.get(region).is_some_and(|points| points.contains(point))
    }

    /// Unlocks a point; `true` when it was locked before.
    pub fn unlock_point(&mut self, region: &RegionId, point: &TeleportPointId) -> bool {
        self.points.entry(region.clone()).or_default().insert(point.clone())
    }

    /// Re-evaluates every requirement until nothing changes; returns the newly unlocked regions in order.
    pub fn evaluate(&mut self, catalog: &RegionCatalog) -> Vec<RegionId> {
        let mut newly = Vec::new();
        loop {
            let mut changed = false;
            for entry in &catalog.regions {
                if self.regions.contains(&entry.id) || entry.unlock == UnlockRequirement::Always {
                    continue;
                }
                let met = match &entry.unlock {
                    UnlockRequirement::Always => true,
                    UnlockRequirement::SitePowered(site) => self.powered_sites.contains(site),
                    UnlockRequirement::RegionUnlocked(other) => {
                        catalog.region(other).is_some_and(|other| self.is_region_unlocked(other))
                    }
                };
                if met {
                    self.regions.insert(entry.id.clone());
                    newly.push(entry.id.clone());
                    changed = true;
                }
            }
            if !changed {
                return newly;
            }
        }
    }

    /// Records a powered site and returns the regions it unlocked (directly or by cascade).
    pub fn power_site(&mut self, site: &SiteId, catalog: &RegionCatalog) -> Vec<RegionId> {
        if !self.powered_sites.insert(site.clone()) {
            return Vec::new();
        }
        self.evaluate(catalog)
    }

    /// Unlocks `region` regardless of its requirement (cheat), then cascades. Unknown or already open
    /// regions change nothing.
    #[cfg_attr(
        not(any(test, feature = "dev")),
        expect(dead_code, reason = "used by the dev cheat handler and the tests")
    )]
    pub fn force_unlock(&mut self, region: &RegionId, catalog: &RegionCatalog) -> Vec<RegionId> {
        let Some(entry) = catalog.region(region) else {
            return Vec::new();
        };
        if self.is_region_unlocked(entry) {
            return Vec::new();
        }
        self.regions.insert(region.clone());
        let mut newly = vec![region.clone()];
        newly.extend(self.evaluate(catalog));
        newly
    }
}

/// Every teleport point of every manifest seen this session (`region -> points`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct PointDirectory(pub BTreeMap<RegionId, BTreeSet<TeleportPointId>>);

impl PointDirectory {
    /// `Some(true)` = the point exists, `Some(false)` = the region is known and has no such point,
    /// `None` = the region's manifest was not seen yet.
    pub fn knows(&self, region: &RegionId, point: &TeleportPointId) -> Option<bool> {
        self.0.get(region).map(|points| points.contains(point))
    }
}

/// `SitePoweredOn` -> requirements -> `RegionUnlocked` (once per region).
pub(super) fn unlock_on_site_powered(
    mut powered: MessageReader<SitePoweredOn>,
    catalog: Option<Res<RegionCatalog>>,
    mut unlocks: ResMut<UnlockState>,
    mut unlocked: MessageWriter<RegionUnlocked>,
) {
    let Some(catalog) = catalog else {
        powered.clear();
        return;
    };
    for fact in powered.read() {
        for region in unlocks.power_site(&fact.site, &catalog) {
            info!("region {region} unlocked by site {}", fact.site);
            unlocked.write(RegionUnlocked { region });
        }
    }
}

/// `RegionEntered` -> the region's points go into the directory; default points unlock (once each).
pub(super) fn unlock_on_region_entered(
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
    mut unlocks: ResMut<UnlockState>,
    mut directory: ResMut<PointDirectory>,
    mut unlocked: MessageWriter<TeleportPointUnlocked>,
) {
    let Some(visit) = current.just_entered(&mut entered) else {
        return;
    };
    let points = &visit.manifest.teleport_points;
    directory.0.insert(visit.region.clone(), points.iter().map(|point| point.id.clone()).collect());
    for point in points.iter().filter(|point| point.unlocked_by_default || point.id == visit.point) {
        if unlocks.unlock_point(&visit.region, &point.id) {
            unlocked.write(TeleportPointUnlocked { region: visit.region.clone(), point: point.id.clone() });
        }
    }
}

/// Observer: `TeleportPadEntered` on a pad unlocks its point (once).
pub(super) fn unlock_on_pad_entered(
    entered: On<TeleportPadEntered>,
    pads: Query<&TeleportPad>,
    mut unlocks: ResMut<UnlockState>,
    mut unlocked: MessageWriter<TeleportPointUnlocked>,
) {
    let Ok(pad) = pads.get(entered.event().entity) else {
        return;
    };
    if unlocks.unlock_point(&pad.region, &pad.point) {
        info!("teleport point {} of {} unlocked", pad.point, pad.region);
        unlocked.write(TeleportPointUnlocked { region: pad.region.clone(), point: pad.point.clone() });
    }
}

/// The single handler of `RegionUnlockRequested` (debug/cheat; only built with the `dev` feature).
#[cfg(feature = "dev")]
pub(super) fn handle_unlock_requests(
    mut requests: MessageReader<crate::events::messages::world::RegionUnlockRequested>,
    catalog: Option<Res<RegionCatalog>>,
    mut unlocks: ResMut<UnlockState>,
    mut unlocked: MessageWriter<RegionUnlocked>,
) {
    let Some(catalog) = catalog else {
        requests.clear();
        return;
    };
    for request in requests.read() {
        let newly = unlocks.force_unlock(&request.region, &catalog);
        if newly.is_empty() {
            warn!("cheat unlock of {}: unknown or already unlocked", request.region);
        }
        for region in newly {
            unlocked.write(RegionUnlocked { region });
        }
    }
}
