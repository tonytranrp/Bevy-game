//! Energy sites: the state machine, the order handler and the output simulation.
//!
//! State machine (`SiteState`): `Broken -> Repairing -> Repaired -> Powered`.
//! - `SiteRepairRequested`: only `Broken` / `Repairing`; consumes one step of the kind's repair plan from
//!   the inventory (all items or none) -> `SiteRepairProgressed`; the first step moves to `Repairing`, the
//!   last to `Repaired` (`EnergySiteStateChanged` for each move).
//! - `SitePowerOnRequested`: only `Repaired` -> `Powered`, `EnergySiteStateChanged` and `SitePoweredOn`
//!   (which drives region unlocks).
//! - `SiteRefuelRequested`: only biomass sites; moves every accepted fuel item from the inventory into the
//!   stock, whole items only, up to `max_fuel`.
//!
//! Refusals: `SiteRequestRefused` with the reason; nothing changes. There is no `Faulted` state (see
//! `SiteState`).
//!
//! Progress lives in [`SiteLedger`] (by `SiteId`): it survives leaving the region and goes into saves. The
//! [`EnergySite`] entities of the loaded region carry the id, the live [`SiteOutput`] and a position.
//! Only the loaded region's sites are simulated.

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::events::messages::chemistry::InventoryChanged;
use crate::events::messages::energy::{
    EnergySiteStateChanged, SiteOutputChanged, SitePowerOnRequested, SitePoweredOn, SiteRefuelRequested, SiteRefusal,
    SiteRepairProgressed, SiteRepairRequested, SiteRequestRefused,
};
use crate::events::messages::world::RegionEntered;
use crate::logic::chemistry::Inventory;
use crate::logic::chemistry::inventory::ItemChange;
use crate::logic::time_weather::{SunSample, WeatherBlend, WindState, WorldClock};
use crate::logic::world::CurrentRegion;
use crate::sdk::world::config::chemistry::ItemAmount;
use crate::sdk::world::config::energy::FuelItem;
use crate::sdk::world::config::{ChemistryConfig, EnergyConfig, OutputModel};
use crate::sdk::world::{EnergySiteKind, RegionScoped, SiteId, SiteState};
use crate::utils::math::cast::{f32_to_u32_saturating, f64_to_f32, u32_to_f32};

use super::model;

/// An energy site of the loaded region.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[require(SiteOutput)]
pub struct EnergySite {
    pub id: SiteId,
    pub kind: EnergySiteKind,
}

/// The site's live output (every frame).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct SiteOutput {
    pub kw: f32,
    /// Reporting band (see `model::output_band`).
    pub band: u32,
}

/// Persistent progress of one site.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteRecord {
    pub kind: EnergySiteKind,
    pub state: SiteState,
    /// Repair steps delivered.
    pub repair_steps: u32,
    /// Hydro reservoir level, for hydro sites.
    pub reservoir_level: Option<f32>,
    /// Fuel stock, for biomass sites.
    pub fuel: Option<f32>,
}

impl SiteRecord {
    /// A site as a new game finds it.
    pub fn new(kind: EnergySiteKind, state: SiteState, config: &EnergyConfig) -> Self {
        let model = config.kind(kind).map(|tuning| &tuning.model);
        Self {
            kind,
            state,
            repair_steps: 0,
            reservoir_level: match model {
                Some(OutputModel::Hydro { initial_level, .. }) => Some(*initial_level),
                _ => None,
            },
            fuel: match model {
                Some(OutputModel::Biomass { initial_fuel, .. }) => Some(*initial_fuel),
                _ => None,
            },
        }
    }

    /// Delivers one repair step of `steps`: the new state, or why not. Pure (items are checked by the caller).
    pub fn repair_step(&mut self, steps: u32) -> Result<(SiteState, SiteState), SiteRefusal> {
        let from = self.state;
        if !matches!(from, SiteState::Broken | SiteState::Repairing) {
            return Err(SiteRefusal::WrongState(from));
        }
        self.repair_steps = self.repair_steps.saturating_add(1).min(steps);
        self.state = if self.repair_steps >= steps { SiteState::Repaired } else { SiteState::Repairing };
        Ok((from, self.state))
    }

    /// Switches a repaired site on. Pure.
    pub fn power_on(&mut self) -> Result<(SiteState, SiteState), SiteRefusal> {
        let from = self.state;
        if from != SiteState::Repaired {
            return Err(SiteRefusal::WrongState(from));
        }
        self.state = SiteState::Powered;
        Ok((from, self.state))
    }
}

/// Every site's progress, by id.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SiteLedger(pub BTreeMap<SiteId, SiteRecord>);

/// On `RegionEntered`: one [`EnergySite`] per manifest site; a ledger record is created on first sight.
pub(super) fn spawn_region_sites(
    mut commands: Commands,
    mut entered: MessageReader<RegionEntered>,
    current: Res<CurrentRegion>,
    config: Res<EnergyConfig>,
    mut ledger: ResMut<SiteLedger>,
) {
    let Some(visit) = current.just_entered(&mut entered) else {
        return;
    };
    for site in &visit.manifest.energy_sites {
        ledger.0.entry(site.id.clone()).or_insert_with(|| SiteRecord::new(site.kind, site.initial_state, &config));
        commands.spawn((
            Name::new(format!("Energy site {}", site.id)),
            EnergySite { id: site.id.clone(), kind: site.kind },
            Transform::from_translation(Vec3::from_array(site.position)),
            RegionScoped(visit.region.clone()),
        ));
    }
}

/// The facts site orders produce.
#[derive(SystemParam)]
pub(super) struct SiteWriters<'w> {
    refused: MessageWriter<'w, SiteRequestRefused>,
    progressed: MessageWriter<'w, SiteRepairProgressed>,
    state: MessageWriter<'w, EnergySiteStateChanged>,
    powered: MessageWriter<'w, SitePoweredOn>,
    inventory: MessageWriter<'w, InventoryChanged>,
}

/// The order readers.
#[derive(SystemParam)]
pub(super) struct SiteOrders<'w, 's> {
    repair: MessageReader<'w, 's, SiteRepairRequested>,
    power: MessageReader<'w, 's, SitePowerOnRequested>,
    refuel: MessageReader<'w, 's, SiteRefuelRequested>,
}

/// The single handler of `SiteRepairRequested`, `SitePowerOnRequested` and `SiteRefuelRequested`
/// (see the module doc). Orders for sites outside the loaded region are refused (`UnknownSite`).
pub(super) fn handle_site_requests(
    mut orders: SiteOrders,
    energy: Res<EnergyConfig>,
    chemistry: Res<ChemistryConfig>,
    mut ledger: ResMut<SiteLedger>,
    mut inventory: ResMut<Inventory>,
    sites: Query<&EnergySite>,
    mut out: SiteWriters,
) {
    let present = |id: &SiteId| sites.iter().any(|site| site.id == *id);
    for request in orders.repair.read() {
        let result = if present(&request.site) {
            repair(&request.site, &energy, &mut ledger, &mut inventory)
        } else {
            Err(SiteRefusal::UnknownSite)
        };
        match result {
            Ok((changes, (from, to), done, total)) => {
                for change in &changes {
                    out.inventory.write(change.message());
                }
                out.progressed.write(SiteRepairProgressed {
                    site: request.site.clone(),
                    progress: u32_to_f32(done) / u32_to_f32(total.max(1)),
                    steps_done: done,
                    steps_total: total,
                });
                if from != to {
                    out.state.write(EnergySiteStateChanged { site: request.site.clone(), from, to });
                }
            }
            Err(reason) => {
                out.refused.write(SiteRequestRefused { site: request.site.clone(), reason });
            }
        }
    }
    for request in orders.power.read() {
        let result = match ledger.0.get_mut(&request.site) {
            Some(record) if present(&request.site) => record.power_on(),
            _ => Err(SiteRefusal::UnknownSite),
        };
        match result {
            Ok((from, to)) => {
                out.state.write(EnergySiteStateChanged { site: request.site.clone(), from, to });
                out.powered.write(SitePoweredOn { site: request.site.clone() });
            }
            Err(reason) => {
                out.refused.write(SiteRequestRefused { site: request.site.clone(), reason });
            }
        }
    }
    for request in orders.refuel.read() {
        let result = if present(&request.site) {
            refuel(&request.site, &energy, &chemistry, &mut ledger, &mut inventory)
        } else {
            Err(SiteRefusal::UnknownSite)
        };
        match result {
            Ok(changes) => {
                for change in &changes {
                    out.inventory.write(change.message());
                }
            }
            Err(reason) => {
                out.refused.write(SiteRequestRefused { site: request.site.clone(), reason });
            }
        }
    }
}

type RepairOutcome = (Vec<ItemChange>, (SiteState, SiteState), u32, u32);

/// One repair step: state check, items (all or none), then the step.
fn repair(
    site: &SiteId,
    energy: &EnergyConfig,
    ledger: &mut SiteLedger,
    inventory: &mut Inventory,
) -> Result<RepairOutcome, SiteRefusal> {
    let Some(record) = ledger.0.get_mut(site) else {
        return Err(SiteRefusal::UnknownSite);
    };
    let Some(tuning) = energy.kind(record.kind) else {
        return Err(SiteRefusal::NoTuning);
    };
    if !matches!(record.state, SiteState::Broken | SiteState::Repairing) {
        return Err(SiteRefusal::WrongState(record.state));
    }
    let Some(changes) = inventory.take_all(&tuning.repair.step_cost) else {
        return Err(SiteRefusal::MissingItems);
    };
    let states = record.repair_step(tuning.repair.steps)?;
    Ok((changes, states, record.repair_steps, tuning.repair.steps))
}

/// Moves accepted fuel items into a biomass site's stock (whole items, up to `max_fuel`).
fn refuel(
    site: &SiteId,
    energy: &EnergyConfig,
    chemistry: &ChemistryConfig,
    ledger: &mut SiteLedger,
    inventory: &mut Inventory,
) -> Result<Vec<ItemChange>, SiteRefusal> {
    let Some(record) = ledger.0.get_mut(site) else {
        return Err(SiteRefusal::UnknownSite);
    };
    let Some(tuning) = energy.kind(record.kind) else {
        return Err(SiteRefusal::NoTuning);
    };
    let OutputModel::Biomass { max_fuel, fuel_items, .. } = &tuning.model else {
        return Err(SiteRefusal::NoFuel);
    };
    let mut fuel = record.fuel.unwrap_or(0.0);
    let mut changes = Vec::new();
    for FuelItem { item, units } in fuel_items {
        if chemistry.item(item).is_none() || *units <= 0.0 {
            continue;
        }
        let room = ((max_fuel - fuel) / units).floor().max(0.0);
        let count = inventory.count(item).min(f32_to_u32_saturating(room));
        if count == 0 {
            continue;
        }
        if let Some(mut taken) = inventory.take_all(&[ItemAmount { item: item.clone(), amount: count }]) {
            fuel += units * u32_to_f32(count);
            changes.append(&mut taken);
        }
    }
    if changes.is_empty() {
        return Err(SiteRefusal::NothingToRefuel);
    }
    record.fuel = Some(fuel.min(*max_fuel));
    Ok(changes)
}

/// What the output models read this frame.
#[derive(SystemParam)]
pub(super) struct WorldInputs<'w> {
    clock: Res<'w, WorldClock>,
    blend: Res<'w, WeatherBlend>,
    wind: Res<'w, WindState>,
    sun: Res<'w, SunSample>,
}

/// `WorldSet::Energy`: output of every site of the loaded region; reservoirs fill and drain, fuel burns.
/// `SiteOutputChanged` when a site moves to another reporting band.
pub(super) fn update_site_outputs(
    inputs: WorldInputs,
    config: Res<EnergyConfig>,
    mut ledger: ResMut<SiteLedger>,
    mut sites: Query<(&EnergySite, &mut SiteOutput)>,
    mut changed: MessageWriter<SiteOutputChanged>,
) {
    let secs = f64_to_f32(inputs.clock.delta_secs);
    for (site, mut output) in &mut sites {
        let Some(record) = ledger.0.get_mut(&site.id) else {
            continue;
        };
        let Some(tuning) = config.kind(site.kind) else {
            continue;
        };
        let powered = record.state == SiteState::Powered;
        let fraction = step_model(record, &tuning.model, powered, secs, &inputs);
        let kw = tuning.rated_kw * fraction;
        let band = model::output_band(output.band, kw, tuning.rated_kw, config.report.bands, config.report.hysteresis);
        if band != output.band {
            changed.write(SiteOutputChanged { site: site.id.clone(), output_kw: kw, band });
        }
        let next = SiteOutput { kw, band };
        if *output != next {
            *output = next;
        }
    }
}

/// Advances one site's stored quantities by `secs` and returns its output fraction (0 unless powered).
fn step_model(record: &mut SiteRecord, model: &OutputModel, powered: bool, secs: f32, inputs: &WorldInputs) -> f32 {
    match model {
        OutputModel::Hydro {
            initial_level,
            min_operating_level,
            base_inflow_per_sec,
            rain_inflow_per_sec,
            drain_per_sec_at_rated,
        } => {
            let level = record.reservoir_level.unwrap_or(*initial_level);
            let fraction = if powered { model::hydro_fraction(level, *min_operating_level) } else { 0.0 };
            record.reservoir_level = Some(model::hydro_level_after(
                level,
                inputs.blend.rain,
                fraction,
                secs,
                *base_inflow_per_sec,
                *rain_inflow_per_sec,
                *drain_per_sec_at_rated,
            ));
            fraction
        }
        OutputModel::Wind { cut_in_mps, rated_mps, cut_out_mps } if powered => {
            model::wind_fraction(inputs.wind.speed_mps, *cut_in_mps, *rated_mps, *cut_out_mps)
        }
        OutputModel::Solar { cloud_loss } if powered => {
            model::solar_fraction(inputs.sun.elevation, inputs.blend.cloud_cover, *cloud_loss)
        }
        OutputModel::Geothermal { availability } if powered => availability.clamp(0.0, 1.0),
        OutputModel::Tidal { period_days, phase_offset_days } if powered => {
            model::tidal_fraction(inputs.clock.total_days(), *period_days, *phase_offset_days)
        }
        OutputModel::Biomass { fuel_per_sec_at_rated, .. } if powered => {
            let fuel = record.fuel.unwrap_or(0.0);
            let fraction = model::biomass_fraction(fuel);
            record.fuel = Some(model::fuel_after(fuel, fraction, secs, *fuel_per_sec_at_rated));
            fraction
        }
        OutputModel::Wind { .. }
        | OutputModel::Solar { .. }
        | OutputModel::Geothermal { .. }
        | OutputModel::Tidal { .. }
        | OutputModel::Biomass { .. } => 0.0,
    }
}
