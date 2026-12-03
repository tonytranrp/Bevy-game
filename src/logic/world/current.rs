//! Where the player is: [`CurrentRegion`] (the region being played, with its manifest) and
//! [`PendingRegion`] (the region being loaded), and the region life cycle around the app states:
//!
//! - `OnEnter(LoadingGame)` ("Entering the world"): the start region is chosen ([`ResumeRegion`] if the
//!   session or a save left one, else the catalog's start region at its entry point) -> `PendingRegion`.
//! - `OnEnter(LoadingGame | LoadingRegion)`: the pending region becomes the load target
//!   (`RegionLoadTarget`, `LoadingSubject` for "Entering <name>") -> `RegionLoadStarted`.
//! - `OnEnter(InGame)`: with a pending region and its loaded manifest -> `CurrentRegion`, one teleport pad
//!   entity per point (`RegionScoped`) -> `RegionEntered` (the arrival transform; the scene moves the player).
//! - `OnExit(InGame)` (travel or return to the menu) -> `RegionLeft`, every `RegionScoped` entity despawned,
//!   `ResumeRegion` remembers where the player was.

use std::sync::Arc;

use bevy::prelude::*;

use crate::events::messages::world::{RegionEntered, RegionLeft, RegionLoadStarted};
use crate::logic::loading::ascii_only;
use crate::sdk::assets::handles::region::LoadedRegion;
use crate::sdk::assets::plan::LoadingSubject;
use crate::sdk::world::config::ChemistryConfig;
use crate::sdk::world::validate::{WorldDataError, validate_content_refs};
use crate::sdk::world::{RegionCatalog, RegionId, RegionLoadTarget, RegionManifest, RegionScoped, TeleportPointId};

/// A region being played.
#[derive(Debug, Clone)]
pub struct RegionVisit {
    pub region: RegionId,
    /// The teleport point the player last arrived at (travel or local teleport).
    pub point: TeleportPointId,
    /// The region's manifest (validated on load).
    pub manifest: Arc<RegionManifest>,
}

/// The region being played (`None` outside `AppState::InGame`).
#[derive(Resource, Debug, Clone, Default)]
pub struct CurrentRegion(pub Option<RegionVisit>);

impl CurrentRegion {
    /// The visit, when a `RegionEntered` arrived since `entered` last read (drains the reader). Used by every
    /// system that spawns region content on arrival.
    pub fn just_entered(&self, entered: &mut MessageReader<RegionEntered>) -> Option<&RegionVisit> {
        let arrived = entered.read().count() > 0;
        self.0.as_ref().filter(|_| arrived)
    }

    /// The visit, if in a region.
    pub fn visit(&self) -> Option<&RegionVisit> {
        self.0.as_ref()
    }

    /// The current region's id.
    pub fn region(&self) -> Option<&RegionId> {
        self.0.as_ref().map(|visit| &visit.region)
    }
}

/// The region being loaded and the point to arrive at. Present from an accepted travel order (or the
/// first-entry choice) until arrival.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct PendingRegion {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// Where the next "Entering the world" goes: the last region left this session, or the saved one.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ResumeRegion {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// A teleport pad of the loaded region (one per manifest point). `TeleportPadEntered` on it unlocks it.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct TeleportPad {
    pub region: RegionId,
    pub point: TeleportPointId,
}

/// `OnEnter(LoadingGame)`: chooses the first region (resume point if it is still valid, else the start).
pub(super) fn choose_first_region(
    mut commands: Commands,
    catalog: Option<Res<RegionCatalog>>,
    resume: Option<Res<ResumeRegion>>,
) {
    let Some(catalog) = catalog else {
        error!("no valid region catalog: the region stage will report it");
        return;
    };
    let resumed = resume.and_then(|resume| {
        catalog.region(&resume.region).map(|_| PendingRegion { region: resume.region.clone(), point: resume.point.clone() })
    });
    let pending = resumed.or_else(|| {
        catalog
            .region(&catalog.start_region)
            .map(|entry| PendingRegion { region: entry.id.clone(), point: entry.entry_point.clone() })
    });
    if let Some(pending) = pending {
        commands.insert_resource(pending);
    }
}

/// `OnEnter(LoadingGame | LoadingRegion)` (after the choice): load target, headline subject, `RegionLoadStarted`.
pub(super) fn announce_region_load(
    mut commands: Commands,
    pending: Option<Res<PendingRegion>>,
    catalog: Option<Res<RegionCatalog>>,
    mut started: MessageWriter<RegionLoadStarted>,
) {
    let Some(pending) = pending else {
        return;
    };
    let name = catalog
        .as_deref()
        .and_then(|catalog| catalog.region(&pending.region))
        .map_or_else(|| pending.region.to_string(), |entry| entry.display_name.clone());
    commands.insert_resource(RegionLoadTarget { region: pending.region.clone() });
    commands.insert_resource(LoadingSubject(ascii_only(&name)));
    started.write(RegionLoadStarted { region: pending.region.clone(), point: pending.point.clone() });
}

/// `OnEnter(InGame)`: arrival in the pending region (see the module doc). Without a pending region or a
/// loaded manifest nothing happens (an error is logged for the latter).
#[allow(clippy::too_many_arguments, reason = "the arrival reads the pending choice, the catalog and the manifest store")]
pub(super) fn arrive_in_region(
    mut commands: Commands,
    pending: Option<Res<PendingRegion>>,
    loaded: Option<Res<LoadedRegion>>,
    manifests: Option<Res<Assets<RegionManifest>>>,
    catalog: Option<Res<RegionCatalog>>,
    chemistry: Option<Res<ChemistryConfig>>,
    mut current: ResMut<CurrentRegion>,
    mut entered: MessageWriter<RegionEntered>,
) {
    let Some(pending) = pending else {
        return;
    };
    commands.remove_resource::<PendingRegion>();
    let manifest = loaded
        .filter(|loaded| loaded.region == pending.region)
        .and_then(|loaded| manifests.as_deref().and_then(|store| store.get(&loaded.manifest)).cloned());
    let Some(manifest) = manifest else {
        error!("arrived without the manifest of region {}: no region is active", pending.region);
        return;
    };
    if manifest.id != pending.region {
        let mismatch = WorldDataError::ManifestMismatch { expected: pending.region.to_string(), found: manifest.id.to_string() };
        error!("{mismatch}");
    }
    for error in chemistry.as_deref().map(|chemistry| validate_content_refs(&manifest, chemistry)).unwrap_or_default() {
        error!("region {}: {error} (that content will not work)", pending.region);
    }
    let entry_point = catalog.as_deref().and_then(|catalog| catalog.region(&pending.region)).map(|entry| entry.entry_point.clone());
    let spec = manifest
        .point(&pending.point)
        .or_else(|| {
            warn!("region {}: point {} not found, arriving at the entry point", pending.region, pending.point);
            entry_point.as_ref().and_then(|point| manifest.point(point))
        })
        .or_else(|| manifest.teleport_points.first());
    let Some(spec) = spec.cloned() else {
        error!("region {} has no teleport point to arrive at", pending.region);
        return;
    };
    for point in &manifest.teleport_points {
        commands.spawn((
            Name::new(format!("Teleport pad {}", point.id)),
            TeleportPad { region: pending.region.clone(), point: point.id.clone() },
            point.transform(),
            RegionScoped(pending.region.clone()),
        ));
    }
    let at = spec.transform();
    current.0 = Some(RegionVisit { region: pending.region.clone(), point: spec.id.clone(), manifest: Arc::new(manifest) });
    info!("entered region {} at {}", pending.region, spec.id);
    entered.write(RegionEntered { region: pending.region.clone(), point: spec.id, at });
}

/// `OnExit(InGame)`: `RegionLeft`, remember the spot, drop the manifest handle. The scoped entities are
/// despawned by `sdk::world::scope::despawn_region_scoped` in the same schedule.
pub(super) fn leave_region(mut commands: Commands, mut current: ResMut<CurrentRegion>, mut left: MessageWriter<RegionLeft>) {
    let Some(visit) = current.0.take() else {
        return;
    };
    commands.insert_resource(ResumeRegion { region: visit.region.clone(), point: visit.point.clone() });
    commands.remove_resource::<LoadedRegion>();
    info!("left region {}", visit.region);
    left.write(RegionLeft { region: visit.region });
}
