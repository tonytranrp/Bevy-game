//! Headless tests of gathering (success, every refusal, depletion and respawn timing) and refining
//! (success, timing, every refusal, reservations).

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::chemistry::{
    GatherRefusal, GatherRefused, GatherRequested, InventoryChanged, RefineCompleted, RefineRefusal, RefineRefused,
    RefineRequested, RefineStarted, ResourceGathered,
};
use crate::events::triggers::world::{ResourceNodeDepleted, ResourceNodeRespawned};
use crate::logic::time_weather::WorldClock;
use crate::logic::world::test_support::{drain, enter_region, id, send, test_region, world_app};
use crate::sdk::world::config::ChemistryConfig;
use crate::sdk::world::{ItemId, NodeId};

use super::nodes::ResourceNode;
use super::refine::RefineStation;
use super::{Inventory, NodeLedger, RefineJobs};

/// Counts of the node triggers, filled by observers.
#[derive(Resource, Default)]
struct NodeTriggers {
    depleted: usize,
    respawned: usize,
}

fn chemistry_app() -> App {
    let mut app = world_app();
    app.init_resource::<NodeTriggers>()
        .add_observer(|_: On<ResourceNodeDepleted>, mut counts: ResMut<NodeTriggers>| counts.depleted += 1)
        .add_observer(|_: On<ResourceNodeRespawned>, mut counts: ResMut<NodeTriggers>| counts.respawned += 1);
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    app
}

fn node(app: &mut App, node_id: &str) -> (Entity, Vec3) {
    app.world_mut()
        .query::<(Entity, &ResourceNode, &Transform)>()
        .iter(app.world())
        .find(|(_, node, _)| node.id.as_str() == node_id)
        .map(|(entity, _, at)| (entity, at.translation))
        .expect("node")
}

fn station(app: &mut App, station_id: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &RefineStation)>()
        .iter(app.world())
        .find(|(_, station)| station.id.as_str() == station_id)
        .map(|(entity, _)| entity)
        .expect("station")
}

fn count(app: &App, item: &str) -> u32 {
    app.world().resource::<Inventory>().count(&id::<ItemId>(item))
}

fn give(app: &mut App, item: &str, amount: u32) {
    let config = app.world().resource::<ChemistryConfig>().clone();
    app.world_mut().resource_mut::<Inventory>().add(&id::<ItemId>(item), amount, &config);
}

/// Moves the world clock forward without running frames in between.
fn skip_clock(app: &mut App, secs: f64) {
    app.world_mut().resource_mut::<WorldClock>().elapsed_secs += secs;
}

#[test]
fn gather_until_depleted_then_respawn_on_time() {
    let mut app = chemistry_app();
    let mut gathered_facts = MessageCursor::<ResourceGathered>::default();
    let mut refused = MessageCursor::<GatherRefused>::default();
    let mut changed = MessageCursor::<InventoryChanged>::default();
    let (quartz, at) = node(&mut app, "test_quartz_01");
    let gatherer = app.world_mut().spawn(Transform::from_translation(at + Vec3::X * 2.0)).id();
    let config = app.world().resource::<ChemistryConfig>().clone();
    let kind = config.node_kind(&id("quartz_outcrop")).expect("kind").clone();

    let mut total = 0;
    let gathers = kind.capacity.div_ceil(kind.per_gather);
    for _ in 0..gathers {
        send(&mut app, GatherRequested { node: quartz, gatherer });
        app.update();
        let facts = drain(&app, &mut gathered_facts);
        assert_eq!(facts.len(), 1);
        total += facts[0].amount;
        assert_eq!(drain(&app, &mut changed).len(), 1);
    }
    assert_eq!(total, kind.capacity);
    assert_eq!(count(&app, "quartz"), kind.capacity);
    assert_eq!(app.world().resource::<NodeTriggers>().depleted, 1);
    let depleted_at = app.world().resource::<WorldClock>().elapsed_secs;
    let respawn_at = app.world().resource::<NodeLedger>().0[&(id("test_region"), id::<NodeId>("test_quartz_01"))];
    assert!((respawn_at - depleted_at - f64::from(kind.respawn_secs)).abs() < 0.2);

    send(&mut app, GatherRequested { node: quartz, gatherer });
    app.update();
    assert_eq!(drain(&app, &mut refused)[0].reason, GatherRefusal::Depleted);

    // Not yet...
    skip_clock(&mut app, f64::from(kind.respawn_secs) - 1.0);
    app.update();
    assert_eq!(app.world().resource::<NodeTriggers>().respawned, 0);
    // ...now.
    skip_clock(&mut app, 1.0);
    app.update();
    assert_eq!(app.world().resource::<NodeTriggers>().respawned, 1);
    assert_eq!(app.world().get::<ResourceNode>(quartz).map(|node| node.amount), Some(kind.capacity));
    assert!(app.world().resource::<NodeLedger>().0.is_empty());
}

#[test]
fn gather_refusals() {
    let mut app = chemistry_app();
    let mut refused = MessageCursor::<GatherRefused>::default();
    let (water, at) = node(&mut app, "test_water_01");
    let far = app.world_mut().spawn(Transform::from_translation(at + Vec3::Z * 50.0)).id();
    let near = app.world_mut().spawn(Transform::from_translation(at)).id();
    let nobody = app.world_mut().spawn_empty().id();

    send(&mut app, GatherRequested { node: near, gatherer: near });
    send(&mut app, GatherRequested { node: water, gatherer: far });
    send(&mut app, GatherRequested { node: water, gatherer: nobody });
    app.update();
    let reasons: Vec<GatherRefusal> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(reasons, [GatherRefusal::UnknownNode, GatherRefusal::OutOfRange, GatherRefusal::OutOfRange]);

    let max = app.world().resource::<ChemistryConfig>().item(&id("fresh_water")).expect("water").max_stack;
    give(&mut app, "fresh_water", max);
    send(&mut app, GatherRequested { node: water, gatherer: near });
    app.update();
    assert_eq!(drain(&app, &mut refused)[0].reason, GatherRefusal::InventoryFull);
    assert_eq!(count(&app, "fresh_water"), max, "the stack limit holds");
    let left = app.world().get::<ResourceNode>(water).map(|node| node.amount);
    let capacity = app.world().resource::<ChemistryConfig>().node_kind(&id("water_source")).map(|kind| kind.capacity);
    assert_eq!(left, capacity, "a refused gather takes nothing");
}

#[test]
fn depleted_nodes_stay_empty_across_region_visits() {
    let mut app = chemistry_app();
    let (copper, at) = node(&mut app, "test_copper_01");
    let gatherer = app.world_mut().spawn(Transform::from_translation(at)).id();
    let capacity =
        app.world().resource::<ChemistryConfig>().node_kind(&id("copper_vein")).map_or(0, |kind| kind.capacity);
    for _ in 0..capacity {
        send(&mut app, GatherRequested { node: copper, gatherer });
        app.update();
    }
    assert_eq!(app.world().get::<ResourceNode>(copper).map(|node| node.amount), Some(0));

    app.world_mut()
        .resource_mut::<NextState<crate::sdk::schedule::AppState>>()
        .set(crate::sdk::schedule::AppState::MainMenu);
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    let (again, _) = node(&mut app, "test_copper_01");
    assert_eq!(app.world().get::<ResourceNode>(again).map(|node| node.amount), Some(0), "still empty on return");
}

#[test]
fn refine_runs_its_time_and_delivers() {
    let mut app = chemistry_app();
    let mut started = MessageCursor::<RefineStarted>::default();
    let mut completed = MessageCursor::<RefineCompleted>::default();
    let electrolyser = station(&mut app, "test_electrolyser");
    give(&mut app, "fresh_water", 5);

    send(&mut app, RefineRequested { station: electrolyser, recipe: id("electrolysis") });
    app.update();
    let start = drain(&app, &mut started);
    assert_eq!(start.len(), 1);
    assert_eq!(count(&app, "fresh_water"), 3, "inputs consumed at the start");
    assert_eq!(app.world().resource::<Inventory>().reserved(&id("hydrogen")), 2, "outputs reserved");
    let duration = f64::from(start[0].secs);

    skip_clock(&mut app, duration - 1.0);
    app.update();
    assert!(drain(&app, &mut completed).is_empty(), "not before its time");
    skip_clock(&mut app, 1.0);
    app.update();
    let done = drain(&app, &mut completed);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].station.as_str(), "test_electrolyser");
    assert_eq!((count(&app, "hydrogen"), count(&app, "oxygen")), (2, 1), "2 H2O -> 2 H2 + O2");
    assert_eq!(app.world().resource::<Inventory>().reserved(&id("hydrogen")), 0);
    assert!(app.world().resource::<RefineJobs>().0.is_empty());
}

#[test]
fn refine_refusals() {
    let mut app = chemistry_app();
    let mut refused = MessageCursor::<RefineRefused>::default();
    let kiln = station(&mut app, "test_kiln");
    let electrolyser = station(&mut app, "test_electrolyser");
    let not_a_station = app.world_mut().spawn_empty().id();

    send(&mut app, RefineRequested { station: not_a_station, recipe: id("electrolysis") });
    send(&mut app, RefineRequested { station: kiln, recipe: id("transmutation") });
    send(&mut app, RefineRequested { station: kiln, recipe: id("electrolysis") });
    send(&mut app, RefineRequested { station: electrolyser, recipe: id("electrolysis") });
    app.update();
    let reasons: Vec<RefineRefusal> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(
        reasons,
        [
            RefineRefusal::UnknownStation,
            RefineRefusal::UnknownRecipe,
            RefineRefusal::WrongStation,
            RefineRefusal::MissingInputs
        ]
    );

    // Busy: a second job on the same station.
    give(&mut app, "fresh_water", 4);
    send(&mut app, RefineRequested { station: electrolyser, recipe: id("electrolysis") });
    send(&mut app, RefineRequested { station: electrolyser, recipe: id("electrolysis") });
    app.update();
    assert_eq!(drain(&app, &mut refused).iter().map(|r| r.reason).collect::<Vec<_>>(), [RefineRefusal::StationBusy]);
    assert_eq!(count(&app, "fresh_water"), 2, "the refused order consumed nothing");

    // No space: the outputs would overflow the stack (counting the running job's reservation).
    let max = app.world().resource::<ChemistryConfig>().item(&id("quicklime")).expect("quicklime").max_stack;
    give(&mut app, "quicklime", max);
    give(&mut app, "limestone", 1);
    send(&mut app, RefineRequested { station: kiln, recipe: id("calcination") });
    app.update();
    assert_eq!(drain(&app, &mut refused).iter().map(|r| r.reason).collect::<Vec<_>>(), [RefineRefusal::NoSpace]);
    assert_eq!(count(&app, "limestone"), 1);
}
