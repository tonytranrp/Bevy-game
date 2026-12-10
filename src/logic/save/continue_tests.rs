//! Continue and New game: the hub's NEW GAME after a continue, and the continue falling back to older saves.

use std::path::Path;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::save::{AutosaveRequested, GameSaved, LoadRefused, SaveRefusal};
use crate::logic::chemistry::Inventory;
use crate::logic::world::placement::ArrivalOverride;
use crate::logic::world::test_support::{drain, id, send};
use crate::sdk::assets::embedded::EmbeddedData as _;
use crate::sdk::save::dto::game::decode;
use crate::sdk::schedule::AppState;

use super::SavePolicy;
use super::slots::SaveSession;
use super::tests::{in_game_with_player, previous_game, save_app, settle};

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

/// The newest save cannot be loaded any more (its region left the catalog): the continue falls back to the next
/// newest save instead of starting a new game; Play waits for the whole decision.
#[test]
fn continue_falls_back_to_the_next_newest_save() {
    use crate::sdk::save::dto::game::encode;

    let dir = tempfile::tempdir().expect("temp dir");
    let game_a = previous_game(dir.path());
    std::fs::copy(dir.path().join("slot_0.sav"), dir.path().join("slot_1.sav")).expect("copy");
    let mut broken = game_a.clone();
    if let Some(visit) = broken.world.current.as_mut() {
        visit.region = id("removed_region");
    }
    std::fs::write(dir.path().join("slot_0.sav"), encode(&broken, "0.1.0").expect("encode")).expect("write");
    set_saved_at(&dir.path().join("slot_0.sav"), 5000);
    set_saved_at(&dir.path().join("slot_1.sav"), 1000);

    let mut b = save_app(dir.path());
    b.world_mut().resource_mut::<SaveSession>().continue_pending = true;
    let mut refused = MessageCursor::<LoadRefused>::default();
    b.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    let mut reasons = Vec::new();
    for _ in 0..10_000 {
        b.update();
        reasons.extend(drain(&b, &mut refused).into_iter().map(|refusal| (refusal.slot, refusal.reason)));
        if b.world().resource::<SaveSession>().continued_from.is_some() {
            break;
        }
        std::thread::yield_now();
    }
    assert_eq!(reasons, vec![(0, SaveRefusal::UnknownRegion(id("removed_region")))]);
    let session = b.world().resource::<SaveSession>().clone();
    assert_eq!((session.continued_from, session.continuing), (Some(1), None));
    assert_eq!(session.game_id, game_a.game_id);
    assert!(!session.is_deciding());
}

/// The hub's new game key (`hub.new_game`, N / gamepad West) orders the same as the NEW GAME button.
#[test]
fn the_new_game_key_orders_a_new_game() {
    use crate::events::messages::save::NewGameRequested;
    use crate::sdk::input::prelude::{HubNewGame, Start, TriggerState};

    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = save_app(dir.path());
    let mut requests = MessageCursor::<NewGameRequested>::default();
    let context = app.world_mut().spawn_empty().id();
    let action = app.world_mut().spawn_empty().id();
    app.world_mut().trigger(Start::<HubNewGame> { context, action, value: true, state: TriggerState::Fired });
    assert_eq!(drain(&app, &mut requests).len(), 1);
}
