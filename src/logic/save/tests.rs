//! Headless tests of saving and loading through the real orders, the IO task pool and temporary folders (never
//! the player's real save folder).

use std::path::Path;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::player::PlacePlayerRequested;
use crate::events::messages::save::{
    AutosaveRefused, AutosaveRequested, GameLoaded, GameSaved, LoadGameRequested, LoadRefused, SaveGameRequested,
    SaveRefusal, SaveRefused,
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
use crate::sdk::assets::embedded::EmbeddedData as _;
use crate::sdk::save::dto::game::decode;
use crate::sdk::save::storage::{SaveRoot, StorageError};
use crate::sdk::schedule::{AppState, GameState};
use crate::sdk::world::RegionCatalog;
use crate::sdk::world::config::ChemistryConfig;

use super::slots::SaveSession;
use super::{SaveJobs, SavePlugin, SavePolicy};

/// World rules + saves, files under `folder`, region-entry autosaves off unless a test wants them.
fn save_app(folder: &Path) -> App {
    let mut app = world_app();
    app.insert_resource(SaveRoot(Some(folder.to_path_buf()))).add_plugins(SavePlugin);
    let mut policy = app.world_mut().resource_mut::<SavePolicy>();
    policy.autosave_on_region_entry = false;
    policy.autosave_interval_secs = 0.0;
    // Dev builds keep the newest save's game id; tests choose it themselves.
    app.world_mut().resource_mut::<SaveSession>().keep_newest_id = false;
    app.update();
    // The startup scan of the slots (who owns which) has finished.
    settle(&mut app);
    app
}

/// Steps until the save jobs and the slot scan are idle (real IO on the task pool; bounded by a wall-clock
/// deadline, no sleeps).
fn settle(app: &mut App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        let scanning = app.world().resource::<super::slots::SlotDirectory>().is_scanning();
        if app.world().resource::<SaveJobs>().is_idle() && !scanning {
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
    let mut requests = MessageCursor::<AutosaveRequested>::default();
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

    // Same frame: a load and a save of the same slot. The save is captured at once (the state it was asked for)
    // but waits; the load goes first and reads the committed file whole; then the save writes its bytes.
    app.world_mut().resource_mut::<Inventory>().set_count(&quartz, 9, &chemistry);
    send(&mut app, LoadGameRequested { slot: 1 });
    send(&mut app, SaveGameRequested { slot: 1 });
    settle(&mut app);
    assert_eq!(app.world().resource::<Inventory>().count(&quartz), 3, "the load read the committed save");
    let file = decode(&std::fs::read(dir.path().join("slot_1.sav")).expect("file")).expect("valid");
    assert!(
        file.world.inventory.iter().any(|stack| stack.item == quartz && stack.count == 9),
        "the deferred save holds the state of the moment it was asked for"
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

/// F5: a save queued behind a running write of its slot is captured when it is asked for, not when the slot frees
/// up: leaving the game in between keeps the player's exact spot.
#[test]
fn a_queued_save_keeps_the_state_of_its_request() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let spot = Transform::from_xyz(3.0, 61.0, 597.0);
    in_game_with_player(&mut app, spot);
    // Two saves of one slot in a row: the second is queued behind the first write (still listed as running in
    // the frame it is accepted: finished writes are collected after the starts).
    send(&mut app, SaveGameRequested { slot: 1 });
    app.update();
    send(&mut app, SaveGameRequested { slot: 1 });
    app.update();
    // Next frame the player returns to the menu (the region goes away) while the second save still waits.
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.update();
    settle(&mut app);
    assert_eq!(app_state(&app), AppState::MainMenu);
    let file = decode(&std::fs::read(dir.path().join("slot_1.sav")).expect("file")).expect("valid");
    assert_eq!(file.player.map(|player| player.at.to_transform()), Some(spot), "the queued save kept the spot");
}

/// Session A plays and autosaves; returns the decoded slot 0 file and the folder.
fn previous_game(dir: &Path) -> crate::sdk::save::dto::game::GameSaveV2 {
    let mut a = save_app(dir);
    a.world_mut().resource_mut::<SaveSession>().continue_pending = false;
    in_game_with_player(&mut a, Transform::from_xyz(1.0, 61.0, 590.0));
    let chemistry = a.world().resource::<ChemistryConfig>().clone();
    a.world_mut().resource_mut::<Inventory>().set_count(&id("quartz"), 5, &chemistry);
    send(&mut a, AutosaveRequested);
    settle(&mut a);
    send(&mut a, AutosaveRequested);
    settle(&mut a);
    decode(&std::fs::read(dir.join("slot_0.sav")).expect("game A autosaved to slot 0")).expect("valid")
}

/// F1: a new game never destroys the previous game's save: ten autosaves (more than the backups) go elsewhere.
#[test]
fn ten_autosaves_of_a_new_game_leave_the_previous_game_intact() {
    let dir = tempfile::tempdir().expect("temp dir");
    let game_a = previous_game(dir.path());
    let backup_a = std::fs::read(dir.path().join("slot_0.sav.bak1")).expect("game A's backup");

    // Session B: a new game (no continue), ten autosaves.
    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = false;
    in_game_with_player(&mut b, Transform::default());
    settle(&mut b);
    let game_b = b.world().resource::<SaveSession>().game_id;
    assert_ne!(game_b, game_a.game_id, "a new game has its own id");
    let mut saved = MessageCursor::<GameSaved>::default();
    let mut slots = Vec::new();
    for _ in 0..10 {
        send(&mut b, AutosaveRequested);
        settle(&mut b);
        slots.extend(drain(&b, &mut saved).iter().map(|fact| fact.slot));
    }
    assert_eq!(slots, vec![1; 10], "the new game autosaves to the first empty slot");
    let slot_0 = decode(&std::fs::read(dir.path().join("slot_0.sav")).expect("slot 0")).expect("valid");
    assert_eq!(slot_0, game_a, "game A's save is untouched");
    assert_eq!(std::fs::read(dir.path().join("slot_0.sav.bak1")).ok(), Some(backup_a), "and so is its backup");
    let slot_1 = decode(&std::fs::read(dir.path().join("slot_1.sav")).expect("slot 1")).expect("valid");
    assert_eq!(slot_1.game_id, game_b);
}

/// F1: with every slot taken by other games an autosave is refused, never written over one.
#[test]
fn autosaves_are_refused_when_every_slot_holds_another_game() {
    let dir = tempfile::tempdir().expect("temp dir");
    let game_a = previous_game(dir.path());
    // Every slot holds game A (copies of its slot 0), before session B scans the folder.
    let slots = SavePolicy::embedded().expect("save policy").slots;
    for slot in 1..slots {
        std::fs::copy(dir.path().join("slot_0.sav"), dir.path().join(format!("slot_{slot}.sav"))).expect("copy");
    }
    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = false;
    in_game_with_player(&mut b, Transform::default());
    settle(&mut b);
    let mut refused = MessageCursor::<AutosaveRefused>::default();
    send(&mut b, AutosaveRequested);
    settle(&mut b);
    assert_eq!(drain(&b, &mut refused), vec![AutosaveRefused { reason: SaveRefusal::NoFreeSlot }]);
    let slot_0 = decode(&std::fs::read(dir.path().join("slot_0.sav")).expect("slot 0")).expect("valid");
    assert_eq!(slot_0.game_id, game_a.game_id);

    // The folder changes behind the session's back: the write-time check still refuses.
    let mut c = save_app(dir.path());
    c.world_mut().resource_mut::<SaveSession>().continue_pending = false;
    c.world_mut().resource_mut::<SaveSession>().autosave_slot = Some(0);
    in_game_with_player(&mut c, Transform::default());
    let mut refused = MessageCursor::<AutosaveRefused>::default();
    send(&mut c, AutosaveRequested);
    // The refusal starts a rescan: collect the facts frame by frame (messages live two frames).
    let mut facts = Vec::new();
    for _ in 0..10_000 {
        c.update();
        facts.extend(drain(&c, &mut refused));
        let scanning = c.world().resource::<super::slots::SlotDirectory>().is_scanning();
        if !facts.is_empty() && c.world().resource::<SaveJobs>().is_idle() && !scanning {
            break;
        }
        std::thread::yield_now();
    }
    assert_eq!(facts, vec![AutosaveRefused { reason: SaveRefusal::OtherGame }]);
    let slot_0 = decode(&std::fs::read(dir.path().join("slot_0.sav")).expect("slot 0")).expect("valid");
    assert_eq!(slot_0.game_id, game_a.game_id, "still game A");
}

/// F1 + end to end: new game -> play -> autosave -> quit -> launch -> the menu continues the newest save -> the
/// world and the player's spot are back, and its autosaves keep rotating the same game's slot.
#[test]
fn quit_and_continue_restores_the_same_game() {
    let dir = tempfile::tempdir().expect("temp dir");
    let spot = Transform::from_xyz(7.0, 61.0, 592.0).with_rotation(Quat::from_rotation_y(0.4));
    let quartz = id("quartz");
    let (game_a, clock_a) = {
        let mut a = save_app(dir.path());
        a.world_mut().resource_mut::<SaveSession>().continue_pending = false;
        a.world_mut().resource_mut::<SavePolicy>().autosave_on_region_entry = true;
        in_game_with_player(&mut a, spot);
        let chemistry = a.world().resource::<ChemistryConfig>().clone();
        a.world_mut().resource_mut::<Inventory>().set_count(&quartz, 4, &chemistry);
        // Travel and come back (the arrival autosave), walk somewhere, autosave and quit right away.
        reenter_region(&mut a, test_region(), "test_spawn");
        settle(&mut a);
        let player = a.world_mut().query_filtered::<Entity, With<Player>>().single(a.world()).expect("player");
        a.world_mut().entity_mut(player).insert(spot);
        send(&mut a, AutosaveRequested);
        a.world_mut().write_message(AppExit::Success);
        a.update();
        (a.world().resource::<SaveSession>().game_id, a.world().resource::<WorldClock>().clone())
    };

    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    let mut loaded = MessageCursor::<GameLoaded>::default();
    b.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    settle(&mut b);
    assert_eq!(drain(&b, &mut loaded), vec![GameLoaded { slot: 0, from_backup: None }], "continued on its own");
    assert_eq!(b.world().resource::<SaveSession>().game_id, game_a, "the session plays game A again");
    assert_eq!(b.world().resource::<Inventory>().count(&quartz), 4);
    assert_eq!(b.world().resource::<WorldClock>().day, clock_a.day);
    assert_eq!(
        b.world().get_resource::<crate::logic::world::current::ResumeRegion>().map(|resume| resume.region.clone()),
        Some(id("test_region"))
    );
    let arriving = b.world().get_resource::<ArrivalOverride>().map(|spot| spot.at);
    assert!(arriving.is_some_and(|at| at.translation.distance(spot.translation) < 1e-3), "{arriving:?}");

    // Playing on: its autosaves go to its own slot 0 (rotating game A's older versions is fine: same game).
    let mut saved = MessageCursor::<GameSaved>::default();
    in_game_with_player(&mut b, spot);
    send(&mut b, AutosaveRequested);
    settle(&mut b);
    assert_eq!(drain(&b, &mut saved).iter().map(|fact| fact.slot).collect::<Vec<_>>(), vec![0]);
}

/// The menu does not continue after the session played, and a dev-style session with continue off starts new.
#[test]
fn continue_happens_once_and_only_before_playing() {
    let dir = tempfile::tempdir().expect("temp dir");
    previous_game(dir.path());
    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    let mut loads = MessageCursor::<LoadGameRequested>::default();
    in_game_with_player(&mut b, Transform::default());
    b.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    settle(&mut b);
    assert!(drain(&b, &mut loads).is_empty(), "the session's own game is in memory: no continue");
    assert!(!b.world().resource::<SaveSession>().continue_pending);
}

/// Sets a slot file's modification time (the directory orders saves by it).
fn set_saved_at(path: &Path, secs: u64) {
    let file = std::fs::OpenOptions::new().write(true).open(path).expect("open");
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)).expect("set time");
}

/// The hub's NEW GAME after a continue: a fresh game and world, Play goes to the start region, and with every
/// slot holding another game its autosave takes the oldest save's slot (the player chose to start over).
#[test]
fn new_game_after_continue_starts_over_and_reuses_the_oldest_slot() {
    use crate::events::messages::save::{NewGameRefused, NewGameRequested, NewGameStarted};
    use crate::logic::world::current::ResumeRegion;

    let dir = tempfile::tempdir().expect("temp dir");
    let game_a = previous_game(dir.path());
    let slots = SavePolicy::embedded().expect("save policy").slots;
    for slot in 1..slots {
        std::fs::copy(dir.path().join("slot_0.sav"), dir.path().join(format!("slot_{slot}.sav"))).expect("copy");
    }
    for slot in 0..slots {
        // Slot 0 newest (continued), slot 2 oldest (taken over by the new game).
        let secs = match slot {
            0 => 4000,
            2 => 1000,
            _ => 2000 + u64::from(slot),
        };
        set_saved_at(&dir.path().join(format!("slot_{slot}.sav")), secs);
    }

    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    b.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    settle(&mut b);
    assert_eq!(b.world().resource::<SaveSession>().continued_from, Some(0));
    assert_eq!(b.world().resource::<SaveSession>().game_id, game_a.game_id);
    assert_eq!(b.world().resource::<Inventory>().count(&id("quartz")), 5);

    let mut started = MessageCursor::<NewGameStarted>::default();
    send(&mut b, NewGameRequested);
    b.update();
    assert_eq!(drain(&b, &mut started).len(), 1);
    let session = b.world().resource::<SaveSession>().clone();
    assert_ne!(session.game_id, game_a.game_id);
    assert_eq!((session.continued_from, session.explicit_new_game), (None, true));
    assert_eq!(b.world().resource::<Inventory>().count(&id("quartz")), 0, "a new game's world");
    assert!(
        b.world().get_resource::<ResumeRegion>().is_none() && b.world().get_resource::<ArrivalOverride>().is_none()
    );

    let mut saved = MessageCursor::<GameSaved>::default();
    in_game_with_player(&mut b, Transform::default());
    send(&mut b, AutosaveRequested);
    settle(&mut b);
    assert_eq!(drain(&b, &mut saved).iter().map(|fact| fact.slot).collect::<Vec<_>>(), vec![2], "the oldest save");
    let slot_0 = decode(&std::fs::read(dir.path().join("slot_0.sav")).expect("slot 0")).expect("valid");
    assert_eq!(slot_0.game_id, game_a.game_id, "the continued save is untouched");

    let mut refused = MessageCursor::<NewGameRefused>::default();
    send(&mut b, NewGameRequested);
    b.update();
    assert_eq!(drain(&b, &mut refused), vec![NewGameRefused { reason: SaveRefusal::NotNow }], "only in the menu");
}

/// Review R2-2: a dev run without `SENTINEL_CONTINUE` keeps the newest save's game id, so its autosaves reuse
/// that slot instead of taking a new slot every run.
#[cfg(feature = "dev")]
#[test]
fn dev_runs_keep_the_newest_game_id() {
    let dir = tempfile::tempdir().expect("temp dir");
    let game_a = previous_game(dir.path());
    let mut dev = save_app(dir.path());
    dev.world_mut().resource_mut::<SaveSession>().keep_newest_id = true;
    dev.update();
    assert_eq!(dev.world().resource::<SaveSession>().game_id, game_a.game_id);
    let mut saved = MessageCursor::<GameSaved>::default();
    in_game_with_player(&mut dev, Transform::default());
    send(&mut dev, AutosaveRequested);
    settle(&mut dev);
    assert_eq!(drain(&dev, &mut saved).iter().map(|fact| fact.slot).collect::<Vec<_>>(), vec![0]);
}
