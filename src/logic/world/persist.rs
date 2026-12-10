//! Conversion between the live world resources and the `WorldSaveV1` DTO (`sdk/save/dto/world.rs`).
//!
//! - [`capture`]: reads the resources of `logic::world`, `logic::time_weather`, `logic::energy` and
//!   `logic::chemistry` (stable ids only, sorted, times relative to the world clock). The saved region is the
//!   current one, else the travel destination (`PendingRegion`), else the resume point.
//! - [`restore`]: replaces those resources from a decoded save. Call it outside a region (menu): the next
//!   "Entering the world" arrives where the save was (`ResumeRegion`) and keeps the saved weather, shown at once
//!   (the blend starts at the saved kind's targets: the save does not keep a blend in progress, so a load during
//!   a change lands on the new weather instead of easing in from calm skies).
//!   Unknown items are dropped, counts capped at their stack limit, job reservations rebuilt.
//!
//! The game save (`logic/save/game.rs`) wraps these with the player's spot; storage is `sdk/save/storage`.

use bevy::prelude::*;

use crate::logic::chemistry::{Inventory, NodeLedger, RefineJob, RefineJobs};
use crate::logic::energy::{SiteLedger, SiteRecord};
use crate::logic::time_weather::{WeatherBlend, WeatherState, WorldClock};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::save::dto::world::{
    ClockV1, DepletedNodeV1, ItemStackV1, RefineJobV1, RegionPointsV1, RegionVisitV1, SiteV1, WeatherV1, WorldSaveV1,
};
use crate::sdk::world::WeatherKind;
use crate::sdk::world::config::{ChemistryConfig, WeatherConfig, WorldClockConfig};
use crate::utils::math::cast::f64_to_f32;

use super::current::{CurrentRegion, PendingRegion, ResumeRegion};
use super::unlocks::UnlockState;

/// The world part of a save, from the live resources (missing resources count as a new game's).
pub fn capture(world: &World) -> WorldSaveV1 {
    // In a region: that one; travelling: the destination; in the menu: where the next entry goes.
    let current = world
        .get_resource::<CurrentRegion>()
        .and_then(|current| {
            current.visit().map(|visit| RegionVisitV1 { region: visit.region.clone(), point: visit.point.clone() })
        })
        .or_else(|| {
            world
                .get_resource::<PendingRegion>()
                .map(|pending| RegionVisitV1 { region: pending.region.clone(), point: pending.point.clone() })
        })
        .or_else(|| {
            world
                .get_resource::<ResumeRegion>()
                .map(|resume| RegionVisitV1 { region: resume.region.clone(), point: resume.point.clone() })
        });
    let default_unlocks = UnlockState::default();
    let unlocks = world.get_resource::<UnlockState>().unwrap_or(&default_unlocks);
    let clock =
        world.get_resource::<WorldClock>().map_or(ClockV1 { day: 0, fraction: 0.0, elapsed_secs: 0.0 }, |clock| {
            ClockV1 { day: clock.day, fraction: clock.fraction, elapsed_secs: clock.elapsed_secs }
        });
    let now = clock.elapsed_secs;
    let weather = world.get_resource::<WeatherState>().cloned().unwrap_or_else(|| WeatherState::new_game(0));
    let wetness = world.get_resource::<WeatherBlend>().map_or(0.0, |blend| blend.wetness);

    WorldSaveV1 {
        current,
        unlocked_regions: unlocks.regions.iter().cloned().collect(),
        unlocked_points: unlocks
            .points
            .iter()
            .filter(|(_, points)| !points.is_empty())
            .map(|(region, points)| RegionPointsV1 { region: region.clone(), points: points.iter().cloned().collect() })
            .collect(),
        powered_sites: unlocks.powered_sites.iter().cloned().collect(),
        sites: world
            .get_resource::<SiteLedger>()
            .map(|ledger| {
                ledger
                    .0
                    .iter()
                    .map(|(site, record)| SiteV1 {
                        site: site.clone(),
                        kind: record.kind,
                        state: record.state,
                        repair_steps: record.repair_steps,
                        reservoir_level: record.reservoir_level,
                        fuel: record.fuel,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        clock,
        weather: WeatherV1 {
            seed: weather.seed,
            rolls: weather.rolls,
            current: weather.current,
            ends_at_secs: weather.ends_at_secs,
            wetness,
        },
        inventory: world
            .get_resource::<Inventory>()
            .map(|inventory| {
                inventory.stacks().map(|(item, count)| ItemStackV1 { item: item.clone(), count }).collect()
            })
            .unwrap_or_default(),
        depleted_nodes: world
            .get_resource::<NodeLedger>()
            .map(|ledger| {
                ledger
                    .0
                    .iter()
                    .map(|((region, node), at)| DepletedNodeV1 {
                        region: region.clone(),
                        node: node.clone(),
                        respawn_at_secs: *at,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        refine_jobs: world
            .get_resource::<RefineJobs>()
            .map(|jobs| {
                jobs.0
                    .iter()
                    .map(|((region, station), job)| RefineJobV1 {
                        region: region.clone(),
                        station: station.clone(),
                        recipe: job.recipe.clone(),
                        remaining_secs: f64_to_f32((job.finishes_at_secs - now).max(0.0)),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Resets the live world resources to a new game's (no region, nothing unlocked or owned, the clock at the
/// configured start, the weather seed from `weather.ron`), through [`restore`] so both paths stay one.
pub fn reset_new_game(world: &mut World) {
    let fraction = world.get_resource::<WorldClockConfig>().map_or(0.0, |config| config.start_fraction);
    let seed = world.get_resource::<WeatherConfig>().map_or(0, |config| config.seed);
    let fresh = WorldSaveV1 {
        current: None,
        unlocked_regions: Vec::new(),
        unlocked_points: Vec::new(),
        powered_sites: Vec::new(),
        sites: Vec::new(),
        clock: ClockV1 { day: 0, fraction, elapsed_secs: 0.0 },
        weather: WeatherV1 { seed, rolls: 0, current: WeatherKind::Clear, ends_at_secs: 0.0, wetness: 0.0 },
        inventory: Vec::new(),
        depleted_nodes: Vec::new(),
        refine_jobs: Vec::new(),
    };
    restore(world, &fresh);
}

/// Replaces the live world resources with `save` (see the module doc).
pub fn restore(world: &mut World, save: &WorldSaveV1) {
    // The config resources always exist in the game (valid file or fallback).
    let Some(chemistry) = world.get_resource::<ChemistryConfig>().cloned().or_else(ChemistryConfig::fallback) else {
        return;
    };
    let clock_config = world.get_resource::<WorldClockConfig>().cloned();

    let mut unlocks = UnlockState {
        regions: save.unlocked_regions.iter().cloned().collect(),
        powered_sites: save.powered_sites.iter().cloned().collect(),
        ..default()
    };
    for entry in &save.unlocked_points {
        unlocks.points.insert(entry.region.clone(), entry.points.iter().cloned().collect());
    }
    world.insert_resource(unlocks);

    let mut ledger = SiteLedger::default();
    for site in &save.sites {
        ledger.0.insert(
            site.site.clone(),
            SiteRecord {
                kind: site.kind,
                state: site.state,
                repair_steps: site.repair_steps,
                reservoir_level: site.reservoir_level,
                fuel: site.fuel,
            },
        );
    }
    world.insert_resource(ledger);

    let phase = clock_config
        .as_ref()
        .map_or(crate::sdk::world::DayPhase::Night, |config| config.phases.phase_at(save.clock.fraction));
    world.insert_resource(WorldClock {
        day: save.clock.day,
        fraction: save.clock.fraction,
        elapsed_secs: save.clock.elapsed_secs,
        delta_secs: 0.0,
        phase,
    });

    let mut weather = WeatherState::new_game(save.weather.seed);
    weather.rolls = save.weather.rolls;
    weather.current = save.weather.current;
    weather.ends_at_secs = save.weather.ends_at_secs;
    weather.region = save.current.as_ref().map(|visit| visit.region.clone());
    weather.blend_started_secs = save.clock.elapsed_secs;
    let targets = world
        .get_resource::<WeatherConfig>()
        .and_then(|config| config.kind(save.weather.current))
        .map(|tuning| tuning.targets);
    if let Some(targets) = targets {
        weather.blend_from = targets;
    }
    world.insert_resource(weather);
    world.insert_resource(targets.map_or(WeatherBlend { wetness: save.weather.wetness, ..default() }, |targets| {
        WeatherBlend {
            cloud_cover: targets.cloud_cover,
            rain: targets.rain,
            fog_density: targets.fog_density,
            wind_mps: targets.wind_mps,
            wetness: save.weather.wetness,
        }
    }));

    let mut inventory = Inventory::default();
    for stack in &save.inventory {
        inventory.set_count(&stack.item, stack.count, &chemistry);
    }
    let mut jobs = RefineJobs::default();
    for job in &save.refine_jobs {
        let Some(recipe) = chemistry.recipe(&job.recipe) else {
            warn!("saved job at {}: unknown recipe {}, dropped", job.station, job.recipe);
            continue;
        };
        inventory.reserve(&recipe.outputs);
        jobs.0.insert(
            (job.region.clone(), job.station.clone()),
            RefineJob {
                recipe: job.recipe.clone(),
                finishes_at_secs: save.clock.elapsed_secs + f64::from(job.remaining_secs),
            },
        );
    }
    world.insert_resource(inventory);
    world.insert_resource(jobs);

    world.insert_resource(NodeLedger(
        save.depleted_nodes
            .iter()
            .map(|node| ((node.region.clone(), node.node.clone()), node.respawn_at_secs))
            .collect(),
    ));

    match &save.current {
        Some(visit) => world.insert_resource(ResumeRegion { region: visit.region.clone(), point: visit.point.clone() }),
        None => {
            world.remove_resource::<ResumeRegion>();
        }
    }
}
