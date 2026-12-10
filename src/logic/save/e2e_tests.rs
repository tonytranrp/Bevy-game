//! End-to-end headless tests of saves through the real loading runner, region travel and the app flow (the
//! shipped loading plan, `LoadingPlugin` + `StatePlugin`): every region change goes through `LoadingRegion` or
//! `LoadingGame`, never through a test shortcut, after the first arrival. Files live in temporary folders.

use std::path::Path;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::window::WindowFocused;

use crate::events::messages::app::{PlayRequested, ReturnToMenuRequested};
use crate::events::messages::player::PlacePlayerRequested;
use crate::events::messages::save::{LoadGameRequested, SaveGameRequested};
use crate::events::messages::world::RegionTravelRequested;
use crate::logic::chemistry::Inventory;
use crate::logic::loading::LoadingPlugin;
use crate::logic::player::Player;
use crate::logic::state::StatePlugin;
use crate::logic::world::test_support::{app_state, drain, enter_region, id, send, test_region, world_app};
use crate::logic::world::{CurrentRegion, UnlockState};
use crate::sdk::assets::plan::{LoadingPlan, LoadingScreenId, StageKind};
use crate::sdk::input::CursorLock;
use crate::sdk::save::dto::game::decode;
use crate::sdk::save::storage::SaveRoot;
use crate::sdk::schedule::AppState;
use crate::sdk::settings::AccessibilitySettings;
use crate::sdk::world::RegionCatalog;
use crate::sdk::world::config::ChemistryConfig;

use super::slots::{SaveSession, SlotDirectory};
use super::{SaveJobs, SavePlugin, SavePolicy};

/// The app flow, the loading runner, the world rules and saves (files under `folder`, autosaves off). The
/// shipped plan, except Boot (not under test): one stub stage.
fn flow_save_app(folder: &Path) -> App {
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
        .add_plugins((LoadingPlugin, StatePlugin))
        .insert_resource(SaveRoot(Some(folder.to_path_buf())))
        .add_plugins(SavePlugin)
        // The region scene is not in this app: answer the terrain stage's ground request with a ready root.
        .add_systems(Update, answer_ground_requests);
    {
        let mut policy = app.world_mut().resource_mut::<SavePolicy>();
        policy.autosave_on_region_entry = false;
        policy.autosave_interval_secs = 0.0;
    }
    app.world_mut().resource_mut::<SaveSession>().continue_pending = false;
    app.world_mut().resource_mut::<SaveSession>().keep_newest_id = false;
    // No ground in these tests: arrivals place the player right away.
    app.world_mut().resource_mut::<RegionCatalog>().arrival.ground_wait_secs = 0.01;
    app.update();
    run_until(&mut app, "startup scan", |app| !app.world().resource::<SlotDirectory>().is_scanning());
    app
}

/// Stand-in for the region scene's `prebuild_ground`: a ready prebuilt root for the region being loaded.
fn answer_ground_requests(
    mut commands: Commands,
    request: Option<Res<crate::sdk::terrain::prebuild::GroundPrebuildRequested>>,
    loaded: Option<Res<crate::sdk::assets::handles::region::LoadedRegion>>,
) {
    let (Some(_), Some(loaded)) = (request, loaded) else { return };
    commands.remove_resource::<crate::sdk::terrain::prebuild::GroundPrebuildRequested>();
    commands.spawn((
        crate::sdk::terrain::prebuild::PrebuiltGround { region: loaded.region.to_string() },
        crate::sdk::terrain::desc::TerrainReady,
    ));
}

/// Steps until `done` (real asset and file IO; bounded, no sleeps) and returns every `PlacePlayerRequested`.
fn run_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) -> Vec<PlacePlayerRequested> {
    let mut placed = MessageCursor::<PlacePlayerRequested>::default();
    let mut sent = Vec::new();
    for _ in 0..20_000 {
        app.update();
        sent.extend(drain(app, &mut placed));
        if done(app) {
            // One more frame: the arrival placement is sent once the player and the region are in place.
            for _ in 0..3 {
                app.update();
                sent.extend(drain(app, &mut placed));
            }
            return sent;
        }
        std::thread::yield_now();
    }
    panic!("{what}: not reached");
}

fn region_of(app: &App) -> Option<String> {
    app.world().resource::<CurrentRegion>().region().map(ToString::to_string)
}

fn in_region(app: &App, region: &str) -> bool {
    app_state(app) == AppState::InGame && region_of(app).as_deref() == Some(region)
}

fn idle(app: &App) -> bool {
    app.world().resource::<SaveJobs>().is_idle() && !app.world().resource::<SlotDirectory>().is_scanning()
}

/// Travel -> save in the new region -> travel back -> load: the load re-enters the saved region through the
/// loading screen and puts the player at the saved spot; then quit, launch, continue and Play: the same again.
#[test]
fn save_in_another_region_then_load_and_continue_through_the_loading_screens() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = flow_save_app(dir.path());
    let player = app.world_mut().spawn((Player, Transform::default())).id();
    enter_region(&mut app, test_region(), "test_spawn");

    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    run_until(&mut app, "in Verdant Valley", |app| in_region(app, "verdant_valley"));

    // Walk somewhere, pick something up, save there.
    let spot = Transform::from_xyz(101.0, 42.0, 715.0).with_rotation(Quat::from_rotation_y(-0.7));
    app.world_mut().entity_mut(player).insert(spot);
    let chemistry = app.world().resource::<ChemistryConfig>().clone();
    let quartz = id("quartz");
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 6, &chemistry);
    send(&mut app, SaveGameRequested { slot: 1 });
    run_until(&mut app, "saved", idle);
    let file = decode(&std::fs::read(dir.path().join("slot_1.sav")).expect("slot 1")).expect("valid");
    assert_eq!(file.player.map(|player| player.region.to_string()).as_deref(), Some("verdant_valley"));
    let unlocks = app.world().resource::<UnlockState>().clone();

    // Back to the test region, lose the quartz.
    send(&mut app, RegionTravelRequested { region: id("test_region"), point: id("test_spawn") });
    run_until(&mut app, "back in the test region", |app| in_region(app, "test_region"));
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 0, &chemistry);

    // Load: the saved region is entered again through "Entering <region>", the player goes to the saved spot.
    send(&mut app, LoadGameRequested { slot: 1 });
    let placements = run_until(&mut app, "loaded into Verdant Valley", |app| in_region(app, "verdant_valley"));
    assert_eq!(app.world().resource::<SaveSession>().continued_from, Some(1), "slot 1 was loaded");
    let last = placements.last().expect("a placement after the load");
    assert_eq!(last.player, player);
    assert!(last.at.translation.distance(spot.translation) < 1e-3, "{:?} vs {:?}", last.at, spot);
    assert_eq!(app.world().resource::<Inventory>().count(&quartz), 6);
    assert_eq!(*app.world().resource::<UnlockState>(), unlocks);

    // Back to the menu and quit; a new launch continues the save and Play arrives at the same spot.
    send(&mut app, ReturnToMenuRequested);
    run_until(&mut app, "in the menu", |app| app_state(app) == AppState::MainMenu);
    app.world_mut().write_message(AppExit::Success);
    app.update();

    let mut next = flow_save_app(dir.path());
    next.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    let player = next.world_mut().spawn((Player, Transform::default())).id();
    next.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    run_until(&mut next, "continued", |app| app.world().resource::<SaveSession>().continued_from.is_some());
    assert_eq!(next.world().resource::<Inventory>().count(&quartz), 6);
    send(&mut next, PlayRequested);
    let placements = run_until(&mut next, "entered the world", |app| in_region(app, "verdant_valley"));
    let last = placements.last().expect("a placement on entry");
    assert_eq!(last.player, player);
    assert!(last.at.translation.distance(spot.translation) < 1e-3, "{:?} vs {:?}", last.at, spot);
}

/// Review R2-3: Play pressed in the very frame the menu opens (the continue decision and its load not done yet)
/// still enters the saved game, never a new one.
#[test]
fn play_waits_for_the_continue_decision() {
    let dir = tempfile::tempdir().expect("temp dir");
    {
        let mut first = flow_save_app(dir.path());
        first.world_mut().spawn((Player, Transform::default()));
        enter_region(&mut first, test_region(), "test_spawn");
        send(&mut first, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
        run_until(&mut first, "in Verdant Valley", |app| in_region(app, "verdant_valley"));
        send(&mut first, SaveGameRequested { slot: 2 });
        run_until(&mut first, "saved", idle);
    }

    let mut next = flow_save_app(dir.path());
    next.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    next.world_mut().spawn((Player, Transform::default()));
    next.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    send(&mut next, PlayRequested);
    run_until(&mut next, "entered the world", |app| app_state(app) == AppState::InGame && region_of(app).is_some());
    assert_eq!(region_of(&next).as_deref(), Some("verdant_valley"), "the continued game, not a new one");
    assert_eq!(next.world().resource::<SaveSession>().continued_from, Some(2));
}

/// The ridge pad's entity in the current region.
fn pad(app: &mut App, point: &str) -> Option<Entity> {
    use crate::logic::world::current::TeleportPad;
    app.world_mut()
        .query::<(Entity, &TeleportPad)>()
        .iter(app.world())
        .find(|(_, pad)| pad.point.as_str() == point)
        .map(|(entity, _)| entity)
}

/// Unlocks and teleport pads across saves in two regions: unlock the ridge in the test region and save; travel,
/// save again in Verdant Valley; then load each save in turn: each one brings back its own unlocks, its region
/// (through the loading screen), its pads, and a local teleport to an unlocked point works after the load.
#[test]
fn unlocks_and_pads_survive_saves_in_each_region() {
    use crate::events::messages::world::{LocalTeleportCompleted, LocalTeleportRequested};
    use crate::events::triggers::world::TeleportPadEntered;

    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = flow_save_app(dir.path());
    app.world_mut().spawn((Player, Transform::default()));
    enter_region(&mut app, test_region(), "test_spawn");
    let ridge = pad(&mut app, "test_ridge_top").expect("ridge pad");
    app.world_mut().trigger(TeleportPadEntered { entity: ridge, by: ridge });
    app.update();
    let ridge_unlocked =
        |app: &App| app.world().resource::<UnlockState>().is_point_unlocked(&id("test_region"), &id("test_ridge_top"));
    assert!(ridge_unlocked(&app));
    send(&mut app, SaveGameRequested { slot: 1 });
    run_until(&mut app, "saved in the test region", idle);

    send(&mut app, RegionTravelRequested { region: id("verdant_valley"), point: id("valley_mouth") });
    run_until(&mut app, "in Verdant Valley", |app| in_region(app, "verdant_valley"));
    let valley_unlocks = app.world().resource::<UnlockState>().clone();
    send(&mut app, SaveGameRequested { slot: 2 });
    run_until(&mut app, "saved in Verdant Valley", idle);

    // Forget the ridge, then load the test-region save: back in the test region, the ridge unlocked again.
    app.world_mut().resource_mut::<UnlockState>().points.clear();
    send(&mut app, LoadGameRequested { slot: 1 });
    run_until(&mut app, "loaded into the test region", |app| in_region(app, "test_region"));
    assert!(ridge_unlocked(&app), "the unlock came back with the save");
    assert!(pad(&mut app, "test_ridge_top").is_some(), "the region's pads are spawned again");
    assert!(pad(&mut app, "valley_mouth").is_none(), "no pad of the other region");
    let mut completed = MessageCursor::<LocalTeleportCompleted>::default();
    send(&mut app, LocalTeleportRequested { point: id("test_ridge_top") });
    app.update();
    assert_eq!(drain(&app, &mut completed).len(), 1, "a local teleport to the restored unlock works");

    // The Verdant Valley save brings back exactly its own unlocks.
    send(&mut app, LoadGameRequested { slot: 2 });
    run_until(&mut app, "loaded into Verdant Valley", |app| in_region(app, "verdant_valley"));
    assert_eq!(*app.world().resource::<UnlockState>(), valley_unlocks);
    assert!(pad(&mut app, "valley_mouth").is_some());
}

/// Without a region catalog (an invalid `regions.ron`), "Entering the world" must still be passable: the region
/// stages block, the player skips them and arrives in the game without a region (the scene then shows the
/// fallback level, `scene/world/levels/test_level.rs`) instead of being left with Quit only.
#[test]
fn an_invalid_catalog_can_be_skipped_into_the_fallback_level() {
    use crate::events::messages::loading::LoadingSkipRequested;
    use crate::logic::loading::{LoadingStageState, StageStatus};

    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = flow_save_app(dir.path());
    app.world_mut().remove_resource::<RegionCatalog>();
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::LoadingGame);
    let mut skipped = Vec::new();
    for _ in 0..20_000 {
        app.update();
        let blocked: Vec<(Entity, String, bool)> = app
            .world_mut()
            .query::<(Entity, &LoadingStageState)>()
            .iter(app.world())
            .filter(|(_, stage)| matches!(stage.status, StageStatus::Blocked(_)))
            .map(|(entity, stage)| (entity, stage.id.clone(), stage.policy.skippable))
            .collect();
        for (stage, id, skippable) in blocked {
            assert!(skippable, "stage {id} is blocked and cannot be skipped: the player can only quit");
            if !skipped.contains(&id) {
                skipped.push(id);
            }
            send(&mut app, LoadingSkipRequested { stage });
        }
        if app_state(&app) == AppState::InGame {
            break;
        }
        std::thread::yield_now();
    }
    assert_eq!(app_state(&app), AppState::InGame, "skipped {skipped:?}");
    assert!(skipped.iter().any(|id| id == "region_catalog"), "{skipped:?}");
    assert_eq!(region_of(&app), None, "no region: the fallback level shows");
}
