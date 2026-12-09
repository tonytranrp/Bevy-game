//! Headless tests of saving and loading through the real orders, the IO task pool and temporary folders (never
//! the player's real save folder).

use std::path::Path;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::player::PlacePlayerRequested;
use crate::events::messages::save::{
    GameLoaded, GameSaved, LoadGameRequested, LoadRefused, SaveGameRequested, SaveRefusal, SaveRefused,
};
use crate::logic::chemistry::Inventory;
use crate::logic::player::Player;
use crate::logic::time_weather::WorldClock;
use crate::logic::world::UnlockState;
use crate::logic::world::current::PendingRegion;
use crate::logic::world::placement::ArrivalOverride;
use crate::logic::world::test_support::{
    app_state, drain, enter_region, id, reenter_region, send, test_region, world_app,
};
use crate::sdk::save::dto::game::decode;
use crate::sdk::save::storage::{SaveRoot, StorageError};
use crate::sdk::schedule::{AppState, GameState};
use crate::sdk::world::RegionCatalog;
use crate::sdk::world::config::ChemistryConfig;

use super::{SaveJobs, SavePlugin, SavePolicy};

/// World rules + saves, files under `folder`, region-entry autosaves off unless a test wants them.
fn save_app(folder: &Path) -> App {
    let mut app = world_app();
    app.insert_resource(SaveRoot(Some(folder.to_path_buf()))).add_plugins(SavePlugin);
    let mut policy = app.world_mut().resource_mut::<SavePolicy>();
    policy.autosave_on_region_entry = false;
    policy.autosave_interval_secs = 0.0;
    app.update();
    app
}

/// Steps until the save jobs are idle (real IO on the task pool; bounded by a wall-clock deadline, no sleeps).
fn settle(app: &mut App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        if app.world().resource::<SaveJobs>().is_idle() {
            app.update();
            return;
        }
        std::thread::yield_now();
    }
    panic!("save jobs did not finish within 2 min");
}

fn in_game_with_player(app: &mut App, at: Transform) -> Entity {
    let player = app.world_mut().spawn((Player, at)).id();
    enter_region(app, test_region(), "test_spawn");
    // No ground in these tests: place right away.
    app.world_mut().resource_mut::<RegionCatalog>().arrival.ground_wait_secs = 0.01;
    app.update();
    player
}

#[test]
fn save_writes_the_slot_and_load_restores_and_places_the_player() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let mut saved = MessageCursor::<GameSaved>::default();
    let mut loaded = MessageCursor::<GameLoaded>::default();
    let mut placed = MessageCursor::<PlacePlayerRequested>::default();
    let spot = Transform::from_xyz(12.0, 61.0, 590.0).with_rotation(Quat::from_rotation_y(1.0));
    let player = in_game_with_player(&mut app, spot);
    let quartz = id("quartz");
    let chemistry = app.world().resource::<ChemistryConfig>().clone();
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 5, &chemistry);
    let clock = app.world().resource::<WorldClock>().clone();
    drain(&app, &mut placed);

    // Saving works while paused.
    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.update();
    send(&mut app, SaveGameRequested { slot: 1 });
    settle(&mut app);
    let facts = drain(&app, &mut saved);
    assert_eq!(facts.len(), 1, "{facts:?}");
    assert_eq!(facts[0].slot, 1);
    let path = dir.path().join("slot_1.sav");
    let bytes = std::fs::read(&path).expect("slot file");
    assert_eq!(u64::try_from(bytes.len()).ok(), Some(facts[0].bytes));
    let file = decode(&bytes).expect("a valid save");
    assert_eq!(file.player.as_ref().map(|player| player.at.to_transform()), Some(spot));
    assert!(file.world.inventory.iter().any(|stack| stack.item == quartz && stack.count == 5));

    // Change the world, then load: everything comes back and the saved region is re-entered.
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 0, &chemistry);
    app.world_mut().resource_mut::<UnlockState>().points.clear();
    app.world_mut().resource_mut::<WorldClock>().day = 99;
    send(&mut app, LoadGameRequested { slot: 1 });
    settle(&mut app);
    assert_eq!(drain(&app, &mut loaded), vec![GameLoaded { slot: 1, from_backup: None }]);
    assert_eq!(app.world().resource::<Inventory>().count(&quartz), 5);
    assert_eq!(app.world().resource::<WorldClock>().day, clock.day);
    assert!(app.world().resource::<UnlockState>().is_point_unlocked(&id("test_region"), &id("test_spawn")));
    assert_eq!(app_state(&app), AppState::LoadingRegion, "the saved region is re-entered");
    assert_eq!(
        app.world().get_resource::<PendingRegion>(),
        Some(&PendingRegion { region: id("test_region"), point: id("test_spawn") })
    );
    assert!(app.world().get_resource::<ArrivalOverride>().is_some());

    // The loading run finishes: the player goes to the saved spot, not the pad.
    enter_region(&mut app, test_region(), "test_spawn");
    for _ in 0..3 {
        app.update();
    }
    let sent = drain(&app, &mut placed);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!((sent[0].player, sent[0].at), (player, spot));
}

#[test]
fn refusals_name_their_reason() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let mut save_refused = MessageCursor::<SaveRefused>::default();
    let mut load_refused = MessageCursor::<LoadRefused>::default();

    send(&mut app, SaveGameRequested { slot: 0 });
    app.update();
    assert_eq!(
        drain(&app, &mut save_refused),
        vec![SaveRefused { slot: 0, reason: SaveRefusal::NotNow }],
        "not in the game"
    );

    in_game_with_player(&mut app, Transform::default());
    let slots = app.world().resource::<SavePolicy>().slots;
    send(&mut app, SaveGameRequested { slot: slots });
    send(&mut app, LoadGameRequested { slot: slots });
    app.update();
    assert_eq!(drain(&app, &mut save_refused), vec![SaveRefused { slot: slots, reason: SaveRefusal::UnknownSlot }]);
    assert_eq!(drain(&app, &mut load_refused), vec![LoadRefused { slot: slots, reason: SaveRefusal::UnknownSlot }]);

    send(&mut app, LoadGameRequested { slot: 2 });
    settle(&mut app);
    assert_eq!(
        drain(&app, &mut load_refused),
        vec![LoadRefused { slot: 2, reason: SaveRefusal::Storage(StorageError::NotFound) }]
    );

    std::fs::create_dir_all(dir.path()).expect("folder");
    std::fs::write(dir.path().join("slot_3.sav"), b"SENTINELSAVE 1\nkind: game\n\nnot really").expect("junk");
    send(&mut app, LoadGameRequested { slot: 3 });
    settle(&mut app);
    let refused = drain(&app, &mut load_refused);
    assert!(
        matches!(
            refused.as_slice(),
            [LoadRefused { slot: 3, reason: SaveRefusal::Storage(StorageError::Corrupt { .. }) }]
        ),
        "{refused:?}"
    );
    assert_eq!(app_state(&app), AppState::InGame, "a failed load changes nothing");

    let mut none = save_app(dir.path());
    none.insert_resource(SaveRoot(None));
    in_game_with_player(&mut none, Transform::default());
    let mut refused_none = MessageCursor::<SaveRefused>::default();
    send(&mut none, SaveGameRequested { slot: 0 });
    none.update();
    assert_eq!(
        drain(&none, &mut refused_none),
        vec![SaveRefused { slot: 0, reason: SaveRefusal::Storage(StorageError::NoStorage) }]
    );
}

#[test]
fn a_damaged_slot_loads_its_backup_and_autosaves_follow_the_policy() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let mut saved = MessageCursor::<GameSaved>::default();
    let mut loaded = MessageCursor::<GameLoaded>::default();
    app.world_mut().resource_mut::<SavePolicy>().autosave_on_region_entry = true;
    in_game_with_player(&mut app, Transform::default());
    settle(&mut app);
    assert!(drain(&app, &mut saved).is_empty(), "no autosave on the first arrival of a new game");
    let autosave_slot = app.world().resource::<SavePolicy>().autosave_slot;
    reenter_region(&mut app, test_region(), "test_spawn");
    settle(&mut app);
    assert_eq!(
        drain(&app, &mut saved).iter().map(|fact| fact.slot).collect::<Vec<_>>(),
        vec![autosave_slot],
        "autosave on the next arrival"
    );

    // A second save makes a backup; then the main file is damaged.
    send(&mut app, SaveGameRequested { slot: autosave_slot });
    settle(&mut app);
    let path = dir.path().join(format!("slot_{autosave_slot}.sav"));
    let mut bytes = std::fs::read(&path).expect("file");
    bytes.truncate(bytes.len() / 2);
    std::fs::write(&path, &bytes).expect("damage");
    send(&mut app, LoadGameRequested { slot: autosave_slot });
    settle(&mut app);
    assert_eq!(drain(&app, &mut loaded), vec![GameLoaded { slot: autosave_slot, from_backup: Some(1) }]);

    // Interval autosave counts game time only while playing.
    let timed_dir = tempfile::tempdir().expect("temp dir");
    let mut timed = save_app(timed_dir.path());
    timed.world_mut().resource_mut::<SavePolicy>().autosave_interval_secs = 0.5;
    in_game_with_player(&mut timed, Transform::default());
    let mut requests = MessageCursor::<SaveGameRequested>::default();
    let mut count = |app: &mut App, frames: usize| -> usize {
        (0..frames)
            .map(|_| {
                app.update();
                drain(app, &mut requests).len()
            })
            .sum()
    };
    assert!(count(&mut timed, 12) >= 2, "autosaves every interval of game time");
    timed.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Paused);
    count(&mut timed, 1);
    assert_eq!(count(&mut timed, 12), 0, "paused time does not count");
}

#[test]
fn one_slot_is_never_read_and_written_at_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    in_game_with_player(&mut app, Transform::default());
    let quartz = id("quartz");
    let chemistry = app.world().resource::<ChemistryConfig>().clone();
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 3, &chemistry);
    send(&mut app, SaveGameRequested { slot: 1 });
    settle(&mut app);

    // Same frame: a load and a save of the same slot. The load goes first and reads the committed file whole;
    // the save waits for it and then captures the loaded state.
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 9, &chemistry);
    send(&mut app, LoadGameRequested { slot: 1 });
    send(&mut app, SaveGameRequested { slot: 1 });
    settle(&mut app);
    assert_eq!(app.world().resource::<Inventory>().count(&quartz), 3, "the load read the committed save");
    let file = decode(&std::fs::read(dir.path().join("slot_1.sav")).expect("file")).expect("valid");
    assert!(
        file.world.inventory.iter().any(|stack| stack.item == quartz && stack.count == 3),
        "the deferred save holds the loaded state"
    );
}

#[test]
fn quitting_finishes_the_save_and_a_newer_slot_file_is_kept_aside() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    in_game_with_player(&mut app, Transform::default());
    // A slot file from a newer build (payload version 2): never loaded, never turned into a backup.
    let newer = crate::sdk::save::storage::envelope::seal("game", 2, "9.0.0", b"(from the future)");
    std::fs::write(dir.path().join("slot_2.sav"), &newer).expect("newer file");

    // Save and quit in the same frame: the save is finished before the app ends.
    send(&mut app, SaveGameRequested { slot: 2 });
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let bytes = std::fs::read(dir.path().join("slot_2.sav")).expect("written before exit");
    assert!(decode(&bytes).is_ok());
    assert_eq!(std::fs::read(dir.path().join("slot_2.sav.corrupt-1")).ok(), Some(newer), "the newer file is kept");
    assert!(!dir.path().join("slot_2.sav.bak1").exists(), "and never became a backup");
}

#[test]
fn loading_in_the_menu_arms_the_next_entry() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let spot = Transform::from_xyz(5.0, 61.0, 595.0);
    in_game_with_player(&mut app, spot);
    send(&mut app, SaveGameRequested { slot: 1 });
    settle(&mut app);

    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.update();
    let mut loaded = MessageCursor::<GameLoaded>::default();
    send(&mut app, LoadGameRequested { slot: 1 });
    settle(&mut app);
    assert_eq!(drain(&app, &mut loaded), vec![GameLoaded { slot: 1, from_backup: None }]);
    assert_eq!(app_state(&app), AppState::MainMenu, "a menu load does not start the game");
    assert_eq!(
        app.world().get_resource::<crate::logic::world::current::ResumeRegion>().map(|resume| resume.region.clone()),
        Some(id("test_region"))
    );
    assert_eq!(app.world().get_resource::<ArrivalOverride>().map(|spot| spot.at), Some(spot));
}
