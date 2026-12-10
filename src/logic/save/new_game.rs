//! "New game" instead of continuing: the `NewGameRequested` order (one handler, [`handle_new_game_requests`]).
//!
//! Accepted only in the main menu while no load runs (`NewGameRefused { NotNow }` otherwise). It starts a new
//! game: a fresh `GameId`, the world resources reset to a new game's (`logic/world/persist.rs::reset_new_game`),
//! no resume point and no saved arrival spot, so the next "Entering the world" starts at the catalog's start
//! region. The session is marked as an explicit new game: when every slot holds another game, its autosaves may
//! take the slot with the oldest save (the player chose to start over; `slots.rs`). Fact: `NewGameStarted`.

use bevy::prelude::*;

use crate::events::messages::save::{NewGameRefused, NewGameRequested, NewGameStarted, SaveRefusal};
use crate::logic::world::persist::reset_new_game;
use crate::logic::world::placement::ArrivalOverride;
use crate::sdk::input::prelude::{HubNewGame, Start};
use crate::sdk::save::dto::game::GameId;
use crate::sdk::schedule::AppState;

use super::autosave::AutosaveGate;
use super::requests::SaveJobs;
use super::slots::SaveSession;

/// The hub's "new game" input (N / gamepad West, `hub.new_game`, active only in the ready lobby) orders the same
/// as the NEW GAME button.
pub(super) fn new_game_input(_press: On<Start<HubNewGame>>, mut requests: MessageWriter<NewGameRequested>) {
    requests.write(NewGameRequested);
}

/// The single handler of `NewGameRequested` (see the module doc).
pub(super) fn handle_new_game_requests(
    mut requests: MessageReader<NewGameRequested>,
    state: Option<Res<State<AppState>>>,
    jobs: Res<SaveJobs>,
    mut commands: Commands,
    mut refused: MessageWriter<NewGameRefused>,
) {
    if requests.read().count() == 0 {
        return;
    }
    let in_menu = state.is_some_and(|state| *state.get() == AppState::MainMenu);
    if !in_menu || jobs.is_loading() {
        refused.write(NewGameRefused { reason: SaveRefusal::NotNow });
        return;
    }
    commands.queue(start_new_game);
}

/// Resets the session and the world to a new game (see the module doc) and reports it.
fn start_new_game(world: &mut World) {
    reset_new_game(world);
    world.remove_resource::<ArrivalOverride>();
    world.insert_resource(AutosaveGate::default());
    world.insert_resource(SaveSession {
        game_id: GameId::fresh(),
        autosave_slot: None,
        continue_pending: false,
        continued_from: None,
        explicit_new_game: true,
        keep_newest_id: false,
        continuing: None,
        continue_failed: Vec::new(),
    });
    info!("new game started");
    world.write_message(NewGameStarted);
}
