//! Travel orders.
//!
//! `RegionTravelRequested` (one handler, [`handle_travel_requests`]), checked in this order:
//! 1. the region catalog is valid (`CatalogUnavailable`);
//! 2. the player is in a region, in `AppState::InGame`, with no travel under way (`NotInRegion`);
//! 3. the target is another region (`SameRegion`: use a local teleport);
//! 4. the region exists (`UnknownRegion`) and is unlocked (`RegionLocked`);
//! 5. the point is the region's entry point or an unlocked point of it; otherwise `UnknownPoint` when the
//!    region's points are known (manifest seen this session) and it is not one of them, else `PointLocked`.
//!
//! Accepted: `PendingRegion` and `NextState(LoadingRegion)`; the rest is the region life cycle
//! (`current.rs`): `RegionLeft`, the "Entering <region>" loading run, `RegionEntered` on arrival.
//! Only the first accepted order of a frame counts; later ones are refused with `NotInRegion`.
//!
//! `LocalTeleportRequested` (one handler, [`handle_local_teleports`]): the point is in the current region
//! (`UnknownPoint`) and unlocked (`PointLocked`); then `LocalTeleportCompleted` with the arrival transform.
//! Logic does not move the player: the scene applies the transform (the player is a scene entity).

use bevy::prelude::*;

use crate::events::messages::world::{
    LocalTeleportCompleted, LocalTeleportRefusal, LocalTeleportRefused, LocalTeleportRequested, RegionTravelRefused,
    RegionTravelRequested, TravelRefusal,
};
use crate::sdk::schedule::AppState;
use crate::sdk::world::{RegionCatalog, RegionId, TeleportPointId};

use super::current::{CurrentRegion, PendingRegion};
use super::unlocks::{PointDirectory, UnlockState};

/// Everything the travel rule reads, for the pure check.
pub struct TravelCheck<'a> {
    pub catalog: Option<&'a RegionCatalog>,
    pub in_game: bool,
    pub travelling: bool,
    pub current: Option<&'a RegionId>,
    pub unlocks: &'a UnlockState,
    pub directory: &'a PointDirectory,
}

impl TravelCheck<'_> {
    /// The travel rule (see the module doc). Pure.
    pub fn check(&self, region: &RegionId, point: &TeleportPointId) -> Result<(), TravelRefusal> {
        let Some(catalog) = self.catalog else {
            return Err(TravelRefusal::CatalogUnavailable);
        };
        let Some(current) = self.current.filter(|_| self.in_game && !self.travelling) else {
            return Err(TravelRefusal::NotInRegion);
        };
        if current == region {
            return Err(TravelRefusal::SameRegion);
        }
        let Some(entry) = catalog.region(region) else {
            return Err(TravelRefusal::UnknownRegion);
        };
        if !self.unlocks.is_region_unlocked(entry) {
            return Err(TravelRefusal::RegionLocked);
        }
        if entry.entry_point == *point || self.unlocks.is_point_unlocked(region, point) {
            return Ok(());
        }
        match self.directory.knows(region, point) {
            Some(false) => Err(TravelRefusal::UnknownPoint),
            Some(true) | None => Err(TravelRefusal::PointLocked),
        }
    }
}

/// The single handler of `RegionTravelRequested` (see the module doc).
pub(super) fn handle_travel_requests(
    mut commands: Commands,
    mut requests: MessageReader<RegionTravelRequested>,
    catalog: Option<Res<RegionCatalog>>,
    state: Res<State<AppState>>,
    pending: Option<Res<PendingRegion>>,
    current: Res<CurrentRegion>,
    unlocks: Res<UnlockState>,
    directory: Res<PointDirectory>,
    mut next: ResMut<NextState<AppState>>,
    mut refused: MessageWriter<RegionTravelRefused>,
) {
    let mut travelling = pending.is_some();
    for request in requests.read() {
        let check = TravelCheck {
            catalog: catalog.as_deref(),
            in_game: *state.get() == AppState::InGame,
            travelling,
            current: current.region(),
            unlocks: &unlocks,
            directory: &directory,
        };
        match check.check(&request.region, &request.point) {
            Ok(()) => {
                info!("travel to {} ({}) accepted", request.region, request.point);
                commands
                    .insert_resource(PendingRegion { region: request.region.clone(), point: request.point.clone() });
                next.set_if_different(AppState::LoadingRegion);
                travelling = true;
            }
            Err(reason) => {
                refused.write(RegionTravelRefused {
                    region: request.region.clone(),
                    point: request.point.clone(),
                    reason,
                });
            }
        }
    }
}

/// The single handler of `LocalTeleportRequested` (see the module doc).
pub(super) fn handle_local_teleports(
    mut requests: MessageReader<LocalTeleportRequested>,
    state: Res<State<AppState>>,
    mut current: ResMut<CurrentRegion>,
    unlocks: Res<UnlockState>,
    mut completed: MessageWriter<LocalTeleportCompleted>,
    mut refused: MessageWriter<LocalTeleportRefused>,
) {
    for request in requests.read() {
        let in_game = *state.get() == AppState::InGame;
        let Some(visit) = current.0.as_mut().filter(|_| in_game) else {
            refused.write(LocalTeleportRefused {
                point: request.point.clone(),
                reason: LocalTeleportRefusal::NotInRegion,
            });
            continue;
        };
        let Some(spec) = visit.manifest.point(&request.point) else {
            refused.write(LocalTeleportRefused {
                point: request.point.clone(),
                reason: LocalTeleportRefusal::UnknownPoint,
            });
            continue;
        };
        if !unlocks.is_point_unlocked(&visit.region, &request.point) {
            refused.write(LocalTeleportRefused {
                point: request.point.clone(),
                reason: LocalTeleportRefusal::PointLocked,
            });
            continue;
        }
        let at = spec.transform();
        visit.point = request.point.clone();
        completed.write(LocalTeleportCompleted { point: request.point.clone(), at });
    }
}
