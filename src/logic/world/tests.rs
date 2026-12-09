//! Headless tests of the world rules: travel and local teleports, unlocks, the region life cycle (with the
//! real loading runner for the first entry and a full travel round trip), the save conversion, and the
//! one-handler-per-order rule.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::window::WindowFocused;

use crate::events::EventCatalog;
use crate::events::EventKind;
use crate::events::messages::energy::SitePoweredOn;
use crate::events::messages::world::{
    LocalTeleportCompleted, LocalTeleportRefusal, LocalTeleportRefused, LocalTeleportRequested, RegionEntered, RegionLeft,
    RegionLoadStarted, RegionTravelRefused, RegionTravelRequested, RegionUnlocked, TeleportPointUnlocked, TravelRefusal,
};
use crate::events::triggers::world::TeleportPadEntered;
use crate::logic::chemistry::{Inventory, NodeLedger, RefineJob, RefineJobs};
use crate::logic::energy::{SiteLedger, SiteRecord};
use crate::logic::loading::LoadingPlugin;
use crate::logic::state::StatePlugin;
use crate::logic::time_weather::{WeatherBlend, WeatherState, WorldClock};
use crate::sdk::assets::plan::{LoadingPlan, LoadingScreenId, LoadingSubject, StageKind};
use crate::sdk::input::CursorLock;
use crate::sdk::save::dto::world::{decode, encode};
use crate::sdk::schedule::AppState;
use crate::sdk::settings::AccessibilitySettings;
use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::{
    EnergySiteKind, ItemId, RegionCatalog, RegionEntry, RegionId, RegionLoadTarget, RegionScoped, SiteId, SiteState, UnlockRequirement,
};
use crate::utils::testing::assert_exact_eq;

use super::persist::{capture, restore};
use super::test_support::{app_state, drain, enter_region, id, send, test_region, world_app};
use super::travel::TravelCheck;
use super::current::{PendingRegion, ResumeRegion, TeleportPad};
use super::{CurrentRegion, PointDirectory, UnlockState};

fn catalog() -> RegionCatalog {
    RegionCatalog::embedded().expect("shipped catalog")
}

fn entry(region: &str, unlock: UnlockRequirement) -> RegionEntry {
    RegionEntry {
        id: id(region),
        display_name: region.to_owned(),
        manifest: format!("Regions/{region}/region.ron"),
        unlock,
        entry_point: id("entry"),
    }
}

/// a (Always) -> b (site s1) -> c (region b); d (site s2).
fn chain_catalog() -> RegionCatalog {
    RegionCatalog {
        version: 1,
        arrival: catalog().arrival,
        start_region: id("a"),
        regions: vec![
            entry("a", UnlockRequirement::Always),
            entry("c", UnlockRequirement::RegionUnlocked(id("b"))),
            entry("b", UnlockRequirement::SitePowered(id("s1"))),
            entry("d", UnlockRequirement::SitePowered(id("s2"))),
        ],
    }
}

#[test]
fn travel_rule_checks_in_order() {
    fn make<'a>(
        catalog: &'a RegionCatalog,
        current: Option<&'a RegionId>,
        in_game: bool,
        travelling: bool,
        unlocks: &'a UnlockState,
        directory: &'a PointDirectory,
    ) -> TravelCheck<'a> {
        TravelCheck { catalog: Some(catalog), in_game, travelling, current, unlocks, directory }
    }

    let catalog = catalog();
    let unlocks = UnlockState::default();
    let mut directory = PointDirectory::default();
    let valley: RegionId = id("verdant_valley");
    let test: RegionId = id("test_region");

    let ok = make(&catalog, Some(&test), true, false, &unlocks, &directory);
    assert_eq!(ok.check(&valley, &id("valley_mouth")), Ok(()), "entry point of an Always region");
    assert_eq!(ok.check(&test, &id("test_spawn")), Err(TravelRefusal::SameRegion));
    assert_eq!(ok.check(&id("atlantis"), &id("x")), Err(TravelRefusal::UnknownRegion));
    assert_eq!(ok.check(&valley, &id("home_base")), Err(TravelRefusal::PointLocked), "region never seen: locked");

    directory.0.insert(valley.clone(), [id("valley_mouth"), id("home_base")].into_iter().collect());
    let known = make(&catalog, Some(&test), true, false, &unlocks, &directory);
    assert_eq!(known.check(&valley, &id("home_base")), Err(TravelRefusal::PointLocked));
    assert_eq!(known.check(&valley, &id("nowhere")), Err(TravelRefusal::UnknownPoint));

    let mut unlocked = UnlockState::default();
    unlocked.unlock_point(&valley, &id("home_base"));
    assert_eq!(make(&catalog, Some(&test), true, false, &unlocked, &directory).check(&valley, &id("home_base")), Ok(()));

    assert_eq!(make(&catalog, None, true, false, &unlocks, &directory).check(&valley, &id("valley_mouth")), Err(TravelRefusal::NotInRegion));
    assert_eq!(make(&catalog, Some(&test), false, false, &unlocks, &directory).check(&valley, &id("valley_mouth")), Err(TravelRefusal::NotInRegion));
    assert_eq!(make(&catalog, Some(&test), true, true, &unlocks, &directory).check(&valley, &id("valley_mouth")), Err(TravelRefusal::NotInRegion));
    let none = TravelCheck { catalog: None, in_game: true, travelling: false, current: Some(&test), unlocks: &unlocks, directory: &directory };
    assert_eq!(none.check(&valley, &id("valley_mouth")), Err(TravelRefusal::CatalogUnavailable));

    let mut locked_catalog = catalog.clone();
    locked_catalog.regions[0].unlock = UnlockRequirement::SitePowered(id("test_dam"));
    let locked = TravelCheck { catalog: Some(&locked_catalog), in_game: true, travelling: false, current: Some(&test), unlocks: &unlocks, directory: &directory };
    assert_eq!(locked.check(&valley, &id("valley_mouth")), Err(TravelRefusal::RegionLocked));
}

#[test]
fn travel_handler_accepts_one_order_and_refuses_the_rest() {
    let mut app = world_app();
    app.update();
    let mut refused = MessageCursor::<RegionTravelRefused>::default();

    // Not in a region yet (Boot).
    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    app.update();
    let first = drain(&app, &mut refused);
    assert_eq!(first.iter().map(|r| r.reason).collect::<Vec<_>>(), [TravelRefusal::NotInRegion]);

    enter_region(&mut app, test_region(), "test_spawn");
    assert_eq!(app_state(&app), AppState::InGame);

    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("home_base") });
    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    app.update();
    let reasons: Vec<TravelRefusal> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(reasons, [TravelRefusal::PointLocked, TravelRefusal::NotInRegion], "the second order is accepted, the third finds travel under way");
    assert_eq!(
        app.world().get_resource::<PendingRegion>(),
        Some(&PendingRegion { region: id("verdant_valley"), point: id("valley_mouth") })
    );
    app.update();
    assert_eq!(app_state(&app), AppState::LoadingRegion);
}

#[test]
fn local_teleport_rules() {
    let mut app = world_app();
    app.update();
    let mut completed = MessageCursor::<LocalTeleportCompleted>::default();
    let mut refused = MessageCursor::<LocalTeleportRefused>::default();

    send(&mut app, LocalTeleportRequested { point: id("test_spawn") });
    app.update();
    assert_eq!(drain(&app, &mut refused)[0].reason, LocalTeleportRefusal::NotInRegion);

    enter_region(&mut app, test_region(), "test_spawn");
    send(&mut app, LocalTeleportRequested { point: id("test_dam") });
    send(&mut app, LocalTeleportRequested { point: id("nowhere") });
    app.update();
    let reasons: Vec<_> = drain(&app, &mut refused).iter().map(|r| r.reason).collect();
    assert_eq!(reasons, [LocalTeleportRefusal::PointLocked, LocalTeleportRefusal::UnknownPoint]);
    assert!(drain(&app, &mut completed).is_empty());

    // Step on the dam pad, then teleport there.
    let pad = app
        .world_mut()
        .query::<(Entity, &TeleportPad)>()
        .iter(app.world())
        .find(|(_, pad)| pad.point.as_str() == "test_dam")
        .map(|(entity, _)| entity)
        .expect("dam pad");
    app.world_mut().trigger(TeleportPadEntered { entity: pad, by: pad });
    send(&mut app, LocalTeleportRequested { point: id("test_dam") });
    app.update();
    let done = drain(&app, &mut completed);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].at.translation, Vec3::new(40.0, 160.0, -300.0));
    assert!((done[0].at.rotation.to_euler(EulerRot::YXZ).0.to_degrees().abs() - 180.0).abs() < 1e-3, "yaw 180");
    let current = app.world().resource::<CurrentRegion>();
    assert_eq!(current.visit().map(|visit| visit.point.as_str()), Some("test_dam"), "the visit follows the player");
}

#[test]
fn site_power_unlocks_exactly_the_right_regions_once() {
    let catalog = chain_catalog();
    let mut unlocks = UnlockState::default();
    assert!(unlocks.is_region_unlocked(&catalog.regions[0]), "Always");
    assert!(!unlocks.is_region_unlocked(&catalog.regions[2]));

    let ids = |regions: Vec<RegionId>| regions.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(ids(unlocks.power_site(&id("s9"), &catalog)), Vec::<String>::new(), "unrelated site");
    assert_eq!(ids(unlocks.power_site(&id("s1"), &catalog)), ["b", "c"], "b by its site, c by the cascade");
    assert_eq!(ids(unlocks.power_site(&id("s1"), &catalog)), Vec::<String>::new(), "only once");
    assert!(!unlocks.regions.contains(&id::<RegionId>("d")));
    assert_eq!(ids(unlocks.force_unlock(&id("d"), &catalog)), ["d"], "cheat");
    assert_eq!(ids(unlocks.force_unlock(&id("d"), &catalog)), Vec::<String>::new());
    assert_eq!(ids(unlocks.force_unlock(&id("zz"), &catalog)), Vec::<String>::new());

    // Through the app: SitePoweredOn -> RegionUnlocked messages, once.
    let mut app = world_app();
    app.insert_resource(catalog);
    let mut unlocked = MessageCursor::<RegionUnlocked>::default();
    app.update();
    send(&mut app, SitePoweredOn { site: id("s1") });
    app.update();
    send(&mut app, SitePoweredOn { site: id("s1") });
    app.update();
    let regions: Vec<String> = drain(&app, &mut unlocked).iter().map(|fact| fact.region.to_string()).collect();
    assert_eq!(regions, ["b", "c"]);
}

#[test]
fn entering_unlocks_default_points_and_pads_unlock_once() {
    let mut app = world_app();
    let mut unlocked = MessageCursor::<TeleportPointUnlocked>::default();
    let mut entered = MessageCursor::<RegionEntered>::default();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    app.update();

    let arrival = drain(&app, &mut entered);
    assert_eq!(arrival.len(), 1);
    assert_eq!((arrival[0].region.as_str(), arrival[0].point.as_str()), ("test_region", "test_spawn"));
    assert_eq!(arrival[0].at.translation, Vec3::new(0.0, 60.0, 600.0));
    let points: Vec<String> = drain(&app, &mut unlocked).iter().map(|fact| fact.point.to_string()).collect();
    assert_eq!(points, ["test_spawn"], "only the default point");
    let directory = app.world().resource::<PointDirectory>();
    assert_eq!(directory.knows(&id("test_region"), &id("test_ridge_top")), Some(true));

    let pads: Vec<(Entity, TeleportPad)> =
        app.world_mut().query::<(Entity, &TeleportPad)>().iter(app.world()).map(|(e, p)| (e, p.clone())).collect();
    assert_eq!(pads.len(), 3, "one pad per point");
    let ridge = pads.iter().find(|(_, pad)| pad.point.as_str() == "test_ridge_top").map(|(e, _)| *e).expect("ridge pad");
    for _ in 0..2 {
        app.world_mut().trigger(TeleportPadEntered { entity: ridge, by: ridge });
    }
    app.update();
    let points: Vec<String> = drain(&app, &mut unlocked).iter().map(|fact| fact.point.to_string()).collect();
    assert_eq!(points, ["test_ridge_top"], "once");
}

#[test]
fn leaving_despawns_the_region_and_remembers_the_spot() {
    let mut app = world_app();
    let mut left = MessageCursor::<RegionLeft>::default();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    app.update();
    let scoped = app.world_mut().query::<&RegionScoped>().iter(app.world()).count();
    assert!(scoped >= 3 + 1 + 6 + 4, "pads, the dam, nodes and stations are region scoped ({scoped})");

    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.update();
    assert_eq!(drain(&app, &mut left).iter().map(|fact| fact.region.to_string()).collect::<Vec<_>>(), ["test_region"]);
    assert_eq!(app.world_mut().query::<&RegionScoped>().iter(app.world()).count(), 0);
    assert!(app.world().resource::<CurrentRegion>().visit().is_none());
    assert_eq!(
        app.world().get_resource::<ResumeRegion>(),
        Some(&ResumeRegion { region: id("test_region"), point: id("test_spawn") })
    );
}

/// The real loading runner and flow handler around the world rules. The shipped plan, except that Boot
/// (not under test) has one stub stage instead of the character assets.
fn flow_app() -> App {
    let mut plan = LoadingPlan::embedded().expect("embedded plan");
    for screen in plan.screens.iter_mut().filter(|screen| screen.screen == LoadingScreenId::Boot) {
        screen.stages.retain(|stage| stage.kind == StageKind::Stub);
        screen.stages.truncate(1);
        for stage in &mut screen.stages {
            stage.enabled = true;
        }
    }
    let mut app = world_app();
    app.add_message::<WindowFocused>()
        .init_resource::<CursorLock>()
        .init_resource::<AccessibilitySettings>()
        .insert_resource(plan)
        .add_plugins(crate::sdk::assets::tracking::plugin)
        .add_plugins((LoadingPlugin, StatePlugin));
    app
}

/// Steps until `done`, with real asset IO (bounded, no sleeps).
fn update_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..20_000 {
        app.update();
        if done(app) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("{what}: not reached");
}

#[test]
fn first_entry_establishes_the_start_region() {
    let mut app = flow_app();
    let mut started = MessageCursor::<RegionLoadStarted>::default();
    let mut entered = MessageCursor::<RegionEntered>::default();
    app.update();
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::LoadingGame);
    app.update();
    let load = drain(&app, &mut started);
    assert_eq!(load.len(), 1);
    assert_eq!((load[0].region.as_str(), load[0].point.as_str()), ("verdant_valley", "valley_mouth"));
    assert_eq!(app.world().get_resource::<RegionLoadTarget>().map(|t| t.region.as_str()), Some("verdant_valley"));
    assert_eq!(app.world().get_resource::<LoadingSubject>().map(|s| s.0.as_str()), Some("Verdant Valley"));

    update_until(&mut app, "in game", |app| app_state(app) == AppState::InGame);
    let arrival = drain(&app, &mut entered);
    assert_eq!(arrival.len(), 1, "RegionEntered on the first entry too");
    assert_eq!(arrival[0].region.as_str(), "verdant_valley");
    assert_eq!(app.world().resource::<CurrentRegion>().region().map(RegionId::as_str), Some("verdant_valley"));
}

#[test]
fn travel_round_trip_through_the_loading_screen() {
    let mut app = flow_app();
    let mut left = MessageCursor::<RegionLeft>::default();
    let mut started = MessageCursor::<RegionLoadStarted>::default();
    let mut entered = MessageCursor::<RegionEntered>::default();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    drain(&app, &mut entered);

    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    update_until(&mut app, "loading region", |app| app_state(app) == AppState::LoadingRegion);
    assert_eq!(drain(&app, &mut left).iter().map(|f| f.region.to_string()).collect::<Vec<_>>(), ["test_region"]);
    assert_eq!(drain(&app, &mut started).iter().map(|f| f.region.to_string()).collect::<Vec<_>>(), ["verdant_valley"]);
    assert!(app.world().resource::<CurrentRegion>().visit().is_none());

    // The loading run: headline names the target region.
    app.update();
    let headline = app.world().get_resource::<crate::logic::loading::LoadingProgress>().map(|p| p.headline.clone());
    assert!(headline.is_some_and(|text| text.contains("Verdant Valley")), "headline shows the region name");

    update_until(&mut app, "back in game", |app| app_state(app) == AppState::InGame);
    let arrival = drain(&app, &mut entered);
    assert_eq!(arrival.len(), 1);
    assert_eq!((arrival[0].region.as_str(), arrival[0].point.as_str()), ("verdant_valley", "valley_mouth"));
    assert_eq!(arrival[0].at.translation, Vec3::new(92.0, 40.0, 722.0));
    assert_eq!(app.world().resource::<CurrentRegion>().region().map(RegionId::as_str), Some("verdant_valley"));
    assert!(app.world().get_resource::<PendingRegion>().is_none());
    let sites: Vec<String> = app.world().resource::<SiteLedger>().0.keys().map(ToString::to_string).collect();
    assert_eq!(sites, ["test_dam", "verdant_dam"], "both regions' sites are remembered");
}

#[test]
fn save_round_trip_through_the_live_resources() {
    let mut app = world_app();
    app.update();
    enter_region(&mut app, test_region(), "test_spawn");
    {
        let world = app.world_mut();
        world.resource_mut::<UnlockState>().regions.insert(id("test_region"));
        world.resource_mut::<UnlockState>().powered_sites.insert(id("test_dam"));
        world.resource_mut::<SiteLedger>().0.insert(
            id::<SiteId>("test_dam"),
            SiteRecord { kind: EnergySiteKind::Hydro, state: SiteState::Repaired, repair_steps: 4, reservoir_level: Some(0.7), fuel: None },
        );
        let config = world.resource::<crate::sdk::world::config::ChemistryConfig>().clone();
        world.resource_mut::<Inventory>().add(&id::<ItemId>("quartz"), 9, &config);
        world.resource_mut::<NodeLedger>().0.insert((id("test_region"), id("test_quartz_01")), 500.0);
        world.resource_mut::<RefineJobs>().0.insert(
            (id("test_region"), id("test_kiln")),
            RefineJob { recipe: id("calcination"), finishes_at_secs: 300.0 },
        );
        let mut clock = world.resource_mut::<WorldClock>();
        clock.day = 2;
        clock.fraction = 0.75;
        clock.elapsed_secs = 250.0;
        world.resource_mut::<WeatherState>().rolls = 11;
        world.resource_mut::<WeatherBlend>().wetness = 0.4;
    }
    let saved = capture(app.world());
    assert_eq!(saved.current.as_ref().map(|visit| visit.region.as_str()), Some("test_region"));
    assert_exact_eq!(saved.refine_jobs[0].remaining_secs, 50.0, "relative to the clock");
    let text = encode(&saved).expect("encode");
    let decoded = decode(&text).expect("decode");
    assert_eq!(decoded, saved);

    let mut fresh = world_app();
    fresh.update();
    restore(fresh.world_mut(), &decoded);
    assert_eq!(capture(fresh.world()), saved, "capture(restore(save)) == save");
    let world = fresh.world();
    assert_eq!(world.resource::<Inventory>().reserved(&id("quicklime")), 1, "job reservation rebuilt");
    assert_eq!(world.resource::<WeatherState>().region.as_ref().map(RegionId::as_str), Some("test_region"));
    assert_eq!(world.get_resource::<ResumeRegion>().map(|resume| resume.point.as_str()), Some("test_spawn"));
    assert_eq!(world.resource::<WorldClock>().phase, crate::sdk::world::DayPhase::Day);
}

/// Every order of the world areas is listed with its single handler; the catalog must not hold an
/// order missing from this table (a new order needs its handler named here and in its module doc).
#[test]
fn every_world_order_has_exactly_one_handler() {
    const HANDLERS: &[(&str, &str)] = &[
        ("RegionTravelRequested", "logic::world::travel::handle_travel_requests"),
        ("LocalTeleportRequested", "logic::world::travel::handle_local_teleports"),
        ("RegionUnlockRequested", "logic::world::unlocks::handle_unlock_requests (dev)"),
        ("SiteRepairRequested", "logic::energy::sites::handle_site_requests"),
        ("SitePowerOnRequested", "logic::energy::sites::handle_site_requests"),
        ("SiteRefuelRequested", "logic::energy::sites::handle_site_requests"),
        ("GatherRequested", "logic::chemistry::gather::handle_gather_requests"),
        ("RefineRequested", "logic::chemistry::refine::handle_refine_requests"),
        ("SaveGameRequested", "logic::save::requests::handle_save_requests"),
        ("LoadGameRequested", "logic::save::requests::handle_load_requests"),
        // The settings order predates the naming rule (`ChangeSetting`, not `...Requested`).
        ("ChangeSetting", "logic::settings::change::handle_change_setting"),
    ];
    let mut app = App::new();
    app.add_plugins(crate::events::EventsPlugin);
    let catalog = app.world().resource::<EventCatalog>();
    let mut orders: Vec<&str> = catalog
        .entries
        .iter()
        .filter(|entry| {
            let world_order = matches!(entry.area, "world" | "energy" | "chemistry" | "save") && entry.name.ends_with("Requested");
            world_order || (entry.area == "settings" && entry.name == "ChangeSetting")
        })
        .inspect(|entry| assert_eq!(entry.kind, EventKind::Message))
        .map(|entry| entry.name)
        .collect();
    orders.sort_unstable();
    let mut listed: Vec<&str> = HANDLERS.iter().map(|(order, _)| *order).collect();
    listed.sort_unstable();
    assert_eq!(orders, listed);
    let mut names: Vec<&str> = catalog.entries.iter().map(|entry| entry.name).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "every event name is registered once");
}
