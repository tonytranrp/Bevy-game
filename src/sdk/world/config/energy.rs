//! Energy-site tuning, from `assets/config/energy_sites.ron` (embedded): per site kind its rated output,
//! repair plan and output model coefficients, plus when output changes are reported. Rules live in
//! `logic/energy`. Fallback: no kinds (sites cannot be repaired and produce nothing).

use bevy::prelude::*;
use serde::Deserialize;

use super::chemistry::{ChemistryConfig, ItemAmount};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::ids::ItemId;
use crate::sdk::world::kinds::EnergySiteKind;
use crate::sdk::world::validate::{WorldDataError, check_non_negative, check_positive, check_unique, check_unit};
use crate::utils::math::cast::u32_to_f32;

const ENERGY_RON: &str = include_str!("../../../../assets/config/energy_sites.ron");

/// All energy-site tuning.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct EnergyConfig {
    /// Schema version (1).
    pub version: u32,
    /// When `SiteOutputChanged` is sent.
    pub report: OutputReport,
    /// One entry per site kind.
    pub kinds: Vec<SiteKindTuning>,
}

/// Output is reported in bands: `bands` equal slices of the rated output. A change is reported when the
/// output moves into another band by more than `hysteresis` (fraction of rated), so noise at a band edge
/// does not flood messages. Zero output is its own band.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct OutputReport {
    pub bands: u32,
    pub hysteresis: f32,
}

/// One site kind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SiteKindTuning {
    pub kind: EnergySiteKind,
    /// Output at full capacity (kW).
    pub rated_kw: f32,
    /// What repairing costs.
    pub repair: RepairPlan,
    /// How output follows the world. Must match `kind`.
    pub model: OutputModel,
}

/// Repair is delivered in `steps`; each step consumes `step_cost` from the inventory.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RepairPlan {
    pub steps: u32,
    pub step_cost: Vec<ItemAmount>,
}

/// Output model coefficients per kind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum OutputModel {
    /// Reservoir level 0..=1. Inflow `base_inflow_per_sec + rain * rain_inflow_per_sec`; a powered dam drains
    /// `drain_per_sec_at_rated * output fraction`. Output fraction = `(level - min_operating_level) /
    /// (1 - min_operating_level)`, 0 below the minimum.
    Hydro {
        initial_level: f32,
        min_operating_level: f32,
        base_inflow_per_sec: f32,
        rain_inflow_per_sec: f32,
        drain_per_sec_at_rated: f32,
    },
    /// Power curve: 0 below cut-in, cubic rise to rated, rated up to cut-out, 0 from cut-out (storm stop).
    Wind { cut_in_mps: f32, rated_mps: f32, cut_out_mps: f32 },
    /// Fraction `sin(sun elevation) * (1 - cloud_loss * cloud_cover)`, 0 at night.
    Solar { cloud_loss: f32 },
    /// Steady fraction `availability`.
    Geothermal { availability: f32 },
    /// Tidal stream: fraction `|cos(2 pi (t + phase_offset_days) / period_days)|^3`, t in world-clock days.
    Tidal { period_days: f32, phase_offset_days: f32 },
    /// Runs at rated while fuel lasts, burning `fuel_per_sec_at_rated` units per game second. A refuel order
    /// moves every accepted fuel item from the inventory into the stock (`units` per item), up to `max_fuel`.
    Biomass { initial_fuel: f32, max_fuel: f32, fuel_per_sec_at_rated: f32, fuel_items: Vec<FuelItem> },
}

/// An item a biomass site burns.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FuelItem {
    pub item: ItemId,
    /// Fuel units one item adds.
    pub units: f32,
}

impl OutputModel {
    /// The site kind this model belongs to.
    pub fn kind(&self) -> EnergySiteKind {
        match self {
            Self::Hydro { .. } => EnergySiteKind::Hydro,
            Self::Wind { .. } => EnergySiteKind::Wind,
            Self::Solar { .. } => EnergySiteKind::Solar,
            Self::Geothermal { .. } => EnergySiteKind::Geothermal,
            Self::Tidal { .. } => EnergySiteKind::Tidal,
            Self::Biomass { .. } => EnergySiteKind::Biomass,
        }
    }

    fn validate(&self, from: &str, errors: &mut Vec<WorldDataError>) {
        let what = |field: &str| format!("{from} {field}");
        match self {
            Self::Hydro {
                initial_level,
                min_operating_level,
                base_inflow_per_sec,
                rain_inflow_per_sec,
                drain_per_sec_at_rated,
            } => {
                check_unit(errors, &what("initial_level"), *initial_level);
                check_unit(errors, &what("min_operating_level"), *min_operating_level);
                if *min_operating_level >= 1.0 {
                    errors.push(WorldDataError::BadNumber { what: what("min_operating_level") });
                }
                check_non_negative(errors, &what("base_inflow_per_sec"), *base_inflow_per_sec);
                check_non_negative(errors, &what("rain_inflow_per_sec"), *rain_inflow_per_sec);
                check_non_negative(errors, &what("drain_per_sec_at_rated"), *drain_per_sec_at_rated);
            }
            Self::Wind { cut_in_mps, rated_mps, cut_out_mps } => {
                check_non_negative(errors, &what("cut_in_mps"), *cut_in_mps);
                if !(cut_in_mps < rated_mps && rated_mps < cut_out_mps && cut_out_mps.is_finite()) {
                    errors.push(WorldDataError::BadNumber { what: what("cut_in < rated < cut_out") });
                }
            }
            Self::Solar { cloud_loss } => check_unit(errors, &what("cloud_loss"), *cloud_loss),
            Self::Geothermal { availability } => check_unit(errors, &what("availability"), *availability),
            Self::Tidal { period_days, phase_offset_days } => {
                check_positive(errors, &what("period_days"), *period_days);
                check_non_negative(errors, &what("phase_offset_days"), *phase_offset_days);
            }
            Self::Biomass { initial_fuel, max_fuel, fuel_per_sec_at_rated, fuel_items } => {
                check_positive(errors, &what("max_fuel"), *max_fuel);
                check_non_negative(errors, &what("initial_fuel"), *initial_fuel);
                if initial_fuel > max_fuel {
                    errors.push(WorldDataError::BadNumber { what: what("initial_fuel > max_fuel") });
                }
                check_positive(errors, &what("fuel_per_sec_at_rated"), *fuel_per_sec_at_rated);
                check_unique(errors, "fuel item", fuel_items.iter().map(|fuel| fuel.item.as_str()));
                for fuel in fuel_items {
                    check_positive(errors, &what(&format!("fuel {} units", fuel.item)), fuel.units);
                }
            }
        }
    }
}

impl EnergyConfig {
    /// The tuning of `kind`, if listed.
    pub fn kind(&self, kind: EnergySiteKind) -> Option<&SiteKindTuning> {
        self.kinds.iter().find(|tuning| tuning.kind == kind)
    }

    /// Repair and fuel items that `chemistry` does not define.
    pub fn check_items(&self, chemistry: &ChemistryConfig) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        for tuning in &self.kinds {
            let from = format!("energy kind {:?}", tuning.kind);
            errors.extend(chemistry.check_items(&tuning.repair.step_cost, &from));
            if let OutputModel::Biomass { fuel_items, .. } = &tuning.model {
                let fuels: Vec<ItemAmount> =
                    fuel_items.iter().map(|fuel| ItemAmount { item: fuel.item.clone(), amount: 1 }).collect();
                errors.extend(chemistry.check_items(&fuels, &from));
            }
        }
        errors
    }
}

impl EmbeddedData for EnergyConfig {
    const NAME: &'static str = "energy config (assets/config/energy_sites.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        ENERGY_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        if self.report.bands == 0 {
            errors.push(WorldDataError::BadNumber { what: "report.bands".to_owned() });
        }
        check_non_negative(&mut errors, "report.hysteresis", self.report.hysteresis);
        if self.report.bands > 0 && self.report.hysteresis * 2.0 >= 1.0 / u32_to_f32(self.report.bands) {
            errors.push(WorldDataError::BadNumber { what: "report.hysteresis must be under half a band".to_owned() });
        }
        for kind in EnergySiteKind::ALL {
            match self.kinds.iter().filter(|tuning| tuning.kind == kind).count() {
                1 => {}
                0 => errors.push(WorldDataError::Missing { what: format!("energy kind {kind:?}") }),
                _ => errors.push(WorldDataError::DuplicateId { what: "energy kind", id: format!("{kind:?}") }),
            }
        }
        for tuning in &self.kinds {
            let from = format!("energy kind {:?}", tuning.kind);
            check_positive(&mut errors, &format!("{from} rated_kw"), tuning.rated_kw);
            if tuning.model.kind() != tuning.kind {
                errors
                    .push(WorldDataError::BadNumber { what: format!("{from} model is for {:?}", tuning.model.kind()) });
            }
            if tuning.repair.steps == 0 || tuning.repair.step_cost.iter().any(|cost| cost.amount == 0) {
                errors.push(WorldDataError::BadNumber { what: format!("{from} repair") });
            }
            tuning.model.validate(&from, &mut errors);
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self { version: Self::VERSION, report: OutputReport { bands: 1, hysteresis: 0.0 }, kinds: Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> EnergyConfig {
        EnergyConfig::embedded().expect("shipped energy_sites.ron is valid")
    }

    fn model_mut(config: &mut EnergyConfig, kind: EnergySiteKind) -> &mut OutputModel {
        &mut config.kinds.iter_mut().find(|tuning| tuning.kind == kind).expect("kind").model
    }

    #[test]
    fn shipped_energy_parses_validates_and_uses_known_items() {
        let config = shipped();
        let chemistry = ChemistryConfig::embedded().expect("shipped recipes.ron");
        assert!(config.check_items(&chemistry).is_empty(), "{:?}", config.check_items(&chemistry));
        for kind in EnergySiteKind::ALL {
            assert_eq!(config.kind(kind).map(|tuning| tuning.model.kind()), Some(kind));
        }
    }

    #[test]
    fn validation_catches_each_failure() {
        let mut missing = shipped();
        missing.kinds.retain(|tuning| tuning.kind != EnergySiteKind::Tidal);
        assert!(missing.validate().iter().any(|e| matches!(e, WorldDataError::Missing { .. })));

        let mut duplicate = shipped();
        duplicate.kinds.push(duplicate.kinds[0].clone());
        assert!(duplicate.validate().iter().any(|e| matches!(e, WorldDataError::DuplicateId { .. })));

        let mut wrong_model = shipped();
        *model_mut(&mut wrong_model, EnergySiteKind::Solar) = OutputModel::Geothermal { availability: 1.0 };
        assert!(!wrong_model.validate().is_empty());

        let mut wind = shipped();
        *model_mut(&mut wind, EnergySiteKind::Wind) =
            OutputModel::Wind { cut_in_mps: 5.0, rated_mps: 4.0, cut_out_mps: 25.0 };
        assert!(!wind.validate().is_empty());

        let mut hydro = shipped();
        if let OutputModel::Hydro { min_operating_level, .. } = model_mut(&mut hydro, EnergySiteKind::Hydro) {
            *min_operating_level = 1.0;
        }
        assert!(!hydro.validate().is_empty());

        let mut bands = shipped();
        bands.report.hysteresis = 0.6;
        assert!(!bands.validate().is_empty());

        let mut repair = shipped();
        repair.kinds[0].repair.steps = 0;
        assert!(!repair.validate().is_empty());

        let mut items = shipped();
        items.kinds[0].repair.step_cost[0].item = ItemId::new("unobtainium").expect("id");
        let chemistry = ChemistryConfig::embedded().expect("recipes");
        assert!(matches!(items.check_items(&chemistry)[0], WorldDataError::UnknownRef { what: "item", .. }));
    }
}
