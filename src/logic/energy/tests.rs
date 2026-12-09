//! Headless tests of the energy site state machine, the order handler and the output update.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::chemistry::InventoryChanged;
use crate::events::messages::energy::{
    EnergySiteStateChanged, SiteOutputChanged, SitePowerOnRequested, SitePoweredOn, SiteRefuelRequested, SiteRefusal,
    SiteRepairProgressed, SiteRepairRequested, SiteRequestRefused,
};
use crate::events::messages::world::RegionUnlocked;
use crate::logic::chemistry::Inventory;
use crate::logic::time_weather::WeatherBlend;
use crate::logic::world::test_support::{drain, enter_region, id, send, test_region, world_app};
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::config::{ChemistryConfig, EnergyConfig, OutputModel};
use crate::sdk::world::manifest::EnergySiteSpec;
use crate::sdk::world::{EnergySiteKind, ItemId, RegionCatalog, RegionEntry, SiteId, SiteState, UnlockRequirement};

use super::sites::{EnergySite, SiteOutput};
use super::{SiteLedger, SiteRecord};

fn give(app: &mut App, item: &str, amount: u32) {
    let config = app.world().resource::<ChemistryConfig>().clone();
    app.world_mut().resource_mut::<Inventory>().add(&id::<ItemId>(item), amount, &config);
}

fn state_of(app: &App, site: &str) -> Option<SiteState> {
    app.world().resource::<SiteLedger>().0.get(&id::<SiteId>(site)).map(|record| record.state)
}

#[test]
fn record_state_machine() {
    let config = EnergyConfig::embedded().expect("energy");
    let mut record = SiteRecord::new(EnergySiteKind::Hydro, SiteState::Broken, &config);
    assert!(record.reservoir_level.is_some() && record.fuel.is_none());
    assert_eq!(record.power_on(), Err(SiteRefusal::WrongState(SiteState::Broken)));
    assert_eq!(record.repair_step(3), Ok((SiteState::Broken, SiteState::Repairing)));
    assert_eq!(record.repair_step(3), Ok((SiteState::Repairing, SiteState::Repairing)));
    assert_eq!(record.repair_step(3), Ok((SiteState::Repairing, SiteState::Repaired)));
    assert_eq!(record.repair_step(3), Err(SiteRefusal::WrongState(SiteState::Repaired)));
    assert_eq!(record.power_on(), Ok((SiteState::Repaired, SiteState::Powered)));
    assert_eq!(record.power_on(), Err(SiteRefusal::WrongState(SiteState::Powered)));
    assert_eq!(record.repair_step(3), Err(SiteRefusal::WrongState(SiteState::Powered)));
    let biomass = SiteRecord::new(EnergySiteKind::Biomass, SiteState::Broken, &config);
    assert!(biomass.fuel.is_some() && biomass.reservoir_level.is_none());
}

#[test]
fn repair_power_on_and_unlock_through_the_app() {
    let mut app = world_app();
    // The test region unlocks a third region when its dam is powered.
    let mut catalog = RegionCatalog::embedded().expect("catalog");
    catalog.regions.push(RegionEntry {
        id: id("next_region"),
        display_name: "Next".to_owned(),
        manifest: "Regions/Next/region.ron".to_owned(),
        unlock: UnlockRequirement::SitePowered(id("test_dam")),
        entry_point: id("entry"),
    });
    app.insert_resource(catalog);
    let mut refused = MessageCursor::<SiteRequestRefused>::default();
    let mut progressed = MessageCursor::<SiteRepairProgressed>::default();
    let mut states = MessageCursor::<EnergySiteStateChanged>::default();
    let mut powered = MessageCursor::<SitePoweredOn>::default();
    let mut unlocked = MessageCursor::<RegionUnlocked>::default();
    let mut inventory = MessageCursor::<InventoryChanged>::default();
    app.update();

    // Out of the region: unknown.
    send(&mut app, SiteRepairRequested { site: id("test_dam") });
    app.update();
    assert_eq!(drain(&app, &mut refused)[0].reason, SiteRefusal::UnknownSite);

    enter_region(&mut app, test_region(), "test_spawn");
    assert_eq!(state_of(&app, "test_dam"), Some(SiteState::Broken));
    assert_eq!(app.world_mut().query::<&EnergySite>().iter(app.world()).count(), 1);

    send(&mut app, SitePowerOnRequested { site: id("test_dam") });
    send(&mut app, SiteRepairRequested { site: id("test_dam") });
    app.update();
    let reasons: Vec<SiteRefusal> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(
        reasons,
        [SiteRefusal::MissingItems, SiteRefusal::WrongState(SiteState::Broken)],
        "repairs are read first"
    );

    let config = app.world().resource::<EnergyConfig>().clone();
    let plan = config.kind(EnergySiteKind::Hydro).expect("hydro").repair.clone();
    for cost in &plan.step_cost {
        give(&mut app, cost.item.as_str(), cost.amount * plan.steps);
    }
    drain(&app, &mut inventory);
    let (mut done, mut moves, mut taken) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..plan.steps {
        send(&mut app, SiteRepairRequested { site: id("test_dam") });
        app.update();
        done.extend(drain(&app, &mut progressed));
        moves.extend(drain(&app, &mut states).iter().map(|fact| (fact.from, fact.to)));
        taken.extend(drain(&app, &mut inventory));
    }
    assert_eq!(done.iter().map(|fact| fact.steps_done).collect::<Vec<_>>(), (1..=plan.steps).collect::<Vec<_>>());
    assert_eq!(done.last().map(|fact| fact.progress), Some(1.0));
    assert_eq!(moves, [(SiteState::Broken, SiteState::Repairing), (SiteState::Repairing, SiteState::Repaired)]);
    assert_eq!(taken.len(), plan.step_cost.len() * plan.steps as usize, "one InventoryChanged per item and step");
    assert!(taken.iter().all(|change| change.delta < 0));
    for cost in &plan.step_cost {
        assert_eq!(app.world().resource::<Inventory>().count(&cost.item), 0, "every step consumed its items");
    }

    send(&mut app, SitePowerOnRequested { site: id("test_dam") });
    app.update();
    assert_eq!(drain(&app, &mut powered).len(), 1);
    assert_eq!(drain(&app, &mut states).iter().map(|fact| fact.to).collect::<Vec<_>>(), [SiteState::Powered]);
    app.update();
    assert_eq!(
        drain(&app, &mut unlocked).iter().map(|fact| fact.region.to_string()).collect::<Vec<_>>(),
        ["next_region"]
    );
    assert_eq!(state_of(&app, "test_dam"), Some(SiteState::Powered));
}

#[test]
fn powered_hydro_produces_and_reports_bands() {
    let mut app = world_app();
    let mut changed = MessageCursor::<SiteOutputChanged>::default();
    app.update();
    let mut manifest = test_region();
    manifest.energy_sites[0].initial_state = SiteState::Powered;
    enter_region(&mut app, manifest, "test_spawn");
    let mut reports = drain(&app, &mut changed);
    for _ in 0..5 {
        app.update();
        reports.extend(drain(&app, &mut changed));
    }
    let output = app.world_mut().query::<&SiteOutput>().single(app.world()).copied().expect("one site");
    let config = app.world().resource::<EnergyConfig>().clone();
    let tuning = config.kind(EnergySiteKind::Hydro).expect("hydro");
    let OutputModel::Hydro { initial_level, min_operating_level, .. } = tuning.model else {
        panic!("hydro model");
    };
    let expected = tuning.rated_kw * (initial_level - min_operating_level) / (1.0 - min_operating_level);
    assert!((output.kw - expected).abs() / expected < 0.01, "{} vs {expected}", output.kw);
    assert_eq!(reports.len(), 1, "one report when output appears, none while it stays in its band");
    assert_eq!(reports[0].band, output.band);

    // A storm fills the lake: the level rises while powered.
    let before = app.world().resource::<SiteLedger>().0[&id::<SiteId>("test_dam")].reservoir_level;
    app.world_mut().insert_resource(WeatherBlend { rain: 1.0, ..default() });
    // Keep the weather systems from overwriting the forced rain: run the energy update directly.
    app.world_mut().run_system_cached(super::sites::update_site_outputs).expect("run");
    let after = app.world().resource::<SiteLedger>().0[&id::<SiteId>("test_dam")].reservoir_level;
    assert!(after >= before, "{after:?} >= {before:?}");
}

#[test]
fn biomass_refuel_rules() {
    let mut app = world_app();
    let mut refused = MessageCursor::<SiteRequestRefused>::default();
    app.update();
    let mut manifest = test_region();
    manifest.energy_sites.push(EnergySiteSpec {
        id: id("test_biomass"),
        display_name: "Biomass".to_owned(),
        kind: EnergySiteKind::Biomass,
        position: [10.0, 100.0, 10.0],
        initial_state: SiteState::Powered,
    });
    enter_region(&mut app, manifest, "test_spawn");

    send(&mut app, SiteRefuelRequested { site: id("test_dam") });
    send(&mut app, SiteRefuelRequested { site: id("test_biomass") });
    app.update();
    let reasons: Vec<SiteRefusal> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(reasons, [SiteRefusal::NoFuel, SiteRefusal::NothingToRefuel]);

    give(&mut app, "charcoal", 3);
    send(&mut app, SiteRefuelRequested { site: id("test_biomass") });
    app.update();
    assert!(drain(&app, &mut refused).is_empty());
    let fuel = app.world().resource::<SiteLedger>().0[&id::<SiteId>("test_biomass")].fuel.expect("fuel");
    assert!(fuel > 25.0 && fuel <= 30.0, "3 charcoal x 10 units, minus what burnt: {fuel}");
    assert_eq!(app.world().resource::<Inventory>().count(&id("charcoal")), 0);
    let output = app
        .world_mut()
        .query::<(&EnergySite, &SiteOutput)>()
        .iter(app.world())
        .find(|(site, _)| site.id.as_str() == "test_biomass")
        .map(|(_, output)| output.kw);
    assert!(output.is_some_and(|kw| kw > 0.0), "burns while fuel lasts");
}
