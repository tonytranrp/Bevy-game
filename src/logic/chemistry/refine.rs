//! Refining stations and their timed jobs.
//!
//! `RefineRequested` rule (one handler): the station exists, the recipe exists, the recipe's station kind
//! matches, the station is idle, every input is held and the outputs will fit once the inputs are taken.
//! Then the inputs are consumed, the outputs' space is reserved and a job runs for `duration_secs` (game
//! time): `RefineStarted`. Otherwise `RefineRefused` with the first failed rule.
//!
//! Jobs live in [`RefineJobs`] (keyed by region and station, against the world clock), not on the station
//! entity: a job keeps running while the player is in another region and completes there too
//! (`RefineCompleted`, outputs into the inventory).

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::chemistry::{
    InventoryChanged, RefineCompleted, RefineRefusal, RefineRefused, RefineRequested, RefineStarted,
};
use crate::events::messages::world::RegionEntered;
use crate::logic::time_weather::WorldClock;
use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::ChemistryConfig;
use crate::sdk::world::{RecipeId, RegionId, RegionScoped, StationId, StationKindId};

use super::inventory::Inventory;

/// A refining station of the loaded region.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct RefineStation {
    pub id: StationId,
    pub region: RegionId,
    pub kind: StationKindId,
}

/// One running job.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineJob {
    pub recipe: RecipeId,
    /// Clock `elapsed_secs` at which it completes.
    pub finishes_at_secs: f64,
}

/// Every running job: `(region, station) -> job`.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct RefineJobs(pub BTreeMap<(RegionId, StationId), RefineJob>);

/// On `RegionEntered`: one [`RefineStation`] per manifest station.
pub(super) fn spawn_region_stations(
    mut commands: Commands,
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
) {
    let Some(visit) = current.just_entered(&mut entered) else {
        return;
    };
    for station in &visit.manifest.stations {
        commands.spawn((
            Name::new(format!("Refining station {}", station.id)),
            RefineStation { id: station.id.clone(), region: visit.region.clone(), kind: station.kind.clone() },
            Transform::from_translation(Vec3::from_array(station.position)),
            RegionScoped(visit.region.clone()),
        ));
    }
}

/// The facts a refine order can produce.
#[derive(SystemParam)]
pub(super) struct RefineWriters<'w> {
    started: MessageWriter<'w, RefineStarted>,
    refused: MessageWriter<'w, RefineRefused>,
    changed: MessageWriter<'w, InventoryChanged>,
}

/// The single handler of `RefineRequested` (see the module doc).
pub(super) fn handle_refine_requests(
    mut requests: MessageReader<RefineRequested>,
    config: Res<ChemistryConfig>,
    clock: Res<WorldClock>,
    mut inventory: ResMut<Inventory>,
    mut jobs: ResMut<RefineJobs>,
    stations: Query<&RefineStation>,
    mut out: RefineWriters,
) {
    for request in requests.read() {
        let refuse = |reason| RefineRefused { station: request.station, recipe: request.recipe.clone(), reason };
        let Ok(station) = stations.get(request.station) else {
            out.refused.write(refuse(RefineRefusal::UnknownStation));
            continue;
        };
        let Some(recipe) = config.recipe(&request.recipe) else {
            out.refused.write(refuse(RefineRefusal::UnknownRecipe));
            continue;
        };
        if recipe.station != station.kind {
            out.refused.write(refuse(RefineRefusal::WrongStation));
            continue;
        }
        let key = (station.region.clone(), station.id.clone());
        if jobs.0.contains_key(&key) {
            out.refused.write(refuse(RefineRefusal::StationBusy));
            continue;
        }
        if !inventory.has_all(&recipe.inputs) {
            out.refused.write(refuse(RefineRefusal::MissingInputs));
            continue;
        }
        if !inventory.fits_after(&recipe.inputs, &recipe.outputs, &config) {
            out.refused.write(refuse(RefineRefusal::NoSpace));
            continue;
        }
        let Some(changes) = inventory.take_all(&recipe.inputs) else {
            out.refused.write(refuse(RefineRefusal::MissingInputs));
            continue;
        };
        inventory.reserve(&recipe.outputs);
        jobs.0.insert(
            key,
            RefineJob {
                recipe: recipe.id.clone(),
                finishes_at_secs: clock.elapsed_secs + f64::from(recipe.duration_secs),
            },
        );
        for change in &changes {
            out.changed.write(change.message());
        }
        out.started.write(RefineStarted {
            station: station.id.clone(),
            recipe: recipe.id.clone(),
            secs: recipe.duration_secs,
        });
    }
}

/// Completes every job whose time passed (in key order): releases its reservation, adds its outputs.
pub(super) fn complete_refine_jobs(
    clock: Res<WorldClock>,
    config: Res<ChemistryConfig>,
    mut inventory: ResMut<Inventory>,
    mut jobs: ResMut<RefineJobs>,
    mut completed: MessageWriter<RefineCompleted>,
    mut changed: MessageWriter<InventoryChanged>,
) {
    let now = clock.elapsed_secs;
    if !jobs.0.values().any(|job| job.finishes_at_secs <= now) {
        return;
    }
    let done: Vec<(RegionId, StationId)> =
        jobs.0.iter().filter(|(_, job)| job.finishes_at_secs <= now).map(|(key, _)| key.clone()).collect();
    for key in done {
        let Some(job) = jobs.0.remove(&key) else {
            continue;
        };
        let Some(recipe) = config.recipe(&job.recipe) else {
            warn!("refining job at {}: recipe {} no longer exists, dropped", key.1, job.recipe);
            continue;
        };
        inventory.release(&recipe.outputs);
        for output in &recipe.outputs {
            if let Some(change) = inventory.add(&output.item, output.amount, &config) {
                changed.write(change.message());
            }
        }
        completed.write(RefineCompleted { station: key.1, recipe: recipe.id.clone(), outputs: recipe.outputs.clone() });
    }
}
