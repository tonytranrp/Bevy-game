//! `--features dev` only: drive saves from environment variables for runtime checks across real process restarts
//! (same pattern as `logic/frontend/dev.rs`). Point the files at a scratch folder with `SENTINEL_DATA_DIR`.
//!
//! - `SENTINEL_AUTO_SAVE_SLOT=<n>`: `SENTINEL_AUTO_SAVE_SECS` (default 5) real seconds after the first region
//!   arrival, save to slot `n` (once).
//! - `SENTINEL_AUTO_LOAD_SLOT=<n>`: on the first region arrival, load slot `n` (once).
//! - `SENTINEL_AUTO_EXIT_SECS=<s>`: quit `s` real seconds after the first region arrival, once no save or load is
//!   running.
//! - `SENTINEL_CONTINUE=1`: "Play = continue the newest save" as in release builds (`slots.rs`). Without it a dev
//!   run starts at the start region with a new world (automated runs stay reproducible) but keeps the newest
//!   save's game id (review R2-2), so its autosaves reuse that one slot instead of taking a new slot per run (four
//!   dev runs used to fill every slot, after which no autosave worked). Point `SENTINEL_DATA_DIR` at a scratch
//!   folder to keep dev saves away from a release build's.
//!
//! Every `GameSaved` / `GameLoaded` logs a one-line world summary (clock, weather, unlocks, sites, inventory,
//! player spot) so two runs can be compared.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::save::{GameLoaded, GameSaved, LoadGameRequested, SaveGameRequested};
use crate::events::messages::world::RegionEntered;
use crate::logic::chemistry::Inventory;
use crate::logic::energy::SiteLedger;
use crate::logic::time_weather::{WeatherState, WorldClock};
use crate::logic::world::UnlockState;
use crate::logic::world::placement::ArrivalOverride;

use super::game::capture_game;
use super::requests::SaveJobs;

const SAVE_SLOT: &str = "SENTINEL_AUTO_SAVE_SLOT";
const SAVE_SECS: &str = "SENTINEL_AUTO_SAVE_SECS";
const LOAD_SLOT: &str = "SENTINEL_AUTO_LOAD_SLOT";
const EXIT_SECS: &str = "SENTINEL_AUTO_EXIT_SECS";
const CONTINUE: &str = "SENTINEL_CONTINUE";
/// Default delay of the automatic save (real seconds after the first arrival).
const DEFAULT_SAVE_SECS: f32 = 5.0;

fn env_number<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok().and_then(|value| value.trim().parse().ok())
}

/// What the environment asked for, and how far it got.
#[derive(Resource, Debug, Default)]
struct DevSaves {
    save: Option<(u32, f32)>,
    load: Option<u32>,
    exit_after: Option<f32>,
    /// Real seconds since the first region arrival (`None` before it).
    since_arrival: Option<f32>,
    saved: bool,
    loaded: bool,
}

pub(super) fn plugin(app: &mut App) {
    let dev = DevSaves {
        save: env_number::<u32>(SAVE_SLOT)
            .map(|slot| (slot, env_number::<f32>(SAVE_SECS).filter(|s| s.is_finite()).unwrap_or(DEFAULT_SAVE_SECS))),
        load: env_number::<u32>(LOAD_SLOT),
        exit_after: env_number::<f32>(EXIT_SECS).filter(|s| s.is_finite() && *s >= 0.0),
        ..default()
    };
    if dev.save.is_some() || dev.load.is_some() || dev.exit_after.is_some() {
        info!("dev saves: {dev:?}");
    }
    let continue_wanted = env_number::<u8>(CONTINUE) == Some(1);
    if let Some(mut session) = app.world_mut().get_resource_mut::<super::slots::SaveSession>() {
        session.continue_pending = continue_wanted;
        session.keep_newest_id = !continue_wanted;
    }
    // Before the save orders are handled, so an automatic load is never raced by the arrival autosave.
    app.insert_resource(dev)
        .add_systems(Update, (drive_dev_saves.before(super::requests::handle_load_requests), log_summary));
    app.add_systems(Update, adopt_newest_game_id.before(super::requests::handle_save_requests));
}

/// Dev runs without `SENTINEL_CONTINUE`: once the slots are scanned, play on under the newest save's game id (see
/// the module doc). Once per session; never after a load or an arrival.
fn adopt_newest_game_id(
    directory: Res<super::slots::SlotDirectory>,
    gate: Res<super::autosave::AutosaveGate>,
    mut session: ResMut<super::slots::SaveSession>,
    mut done: Local<bool>,
) {
    if !session.keep_newest_id || *done || directory.is_scanning() {
        return;
    }
    let Some(owners) = directory.owners() else { return };
    *done = true;
    if gate.loaded || gate.arrivals > 0 || session.continued_from.is_some() {
        return;
    }
    let newest = super::slots::newest_save(owners).and_then(|slot| owners.get(usize::try_from(slot).ok()?));
    if let Some(crate::sdk::save::dto::game::SlotOwner::Game { game_id, .. }) = newest {
        info!("dev saves: new world, kept the newest save's game id {game_id}");
        session.adopt(*game_id);
    }
}

fn drive_dev_saves(
    time: Res<Time<Real>>,
    mut dev: ResMut<DevSaves>,
    jobs: Res<SaveJobs>,
    mut entered: MessageReader<RegionEntered>,
    mut saves: MessageWriter<SaveGameRequested>,
    mut loads: MessageWriter<LoadGameRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    let arrived = entered.read().count() > 0;
    if arrived && dev.since_arrival.is_none() {
        dev.since_arrival = Some(0.0);
        if let Some(slot) = dev.load.filter(|_| !dev.loaded) {
            dev.loaded = true;
            info!("dev saves: loading slot {slot}");
            loads.write(LoadGameRequested { slot });
        }
    }
    let Some(since) = dev.since_arrival.map(|since| since + time.delta_secs()) else {
        return;
    };
    dev.since_arrival = Some(since);
    if let Some((slot, after)) = dev.save.filter(|(_, after)| !dev.saved && since >= *after) {
        dev.saved = true;
        info!("dev saves: saving slot {slot} after {after} s");
        saves.write(SaveGameRequested { slot });
    }
    if dev.exit_after.is_some_and(|after| since >= after) && jobs.is_idle() {
        info!("dev saves: exiting after {since:.1} s");
        exit.write(AppExit::Success);
    }
}

/// Logs the world summary after each save and load (exclusive: reads the same capture a save writes; its own
/// cursors, so the facts stay for every other reader).
fn log_summary(
    world: &mut World,
    mut saved_cursor: Local<MessageCursor<GameSaved>>,
    mut loaded_cursor: Local<MessageCursor<GameLoaded>>,
) {
    let saved: Vec<u32> = world
        .get_resource::<Messages<GameSaved>>()
        .map(|messages| saved_cursor.read(messages).map(|fact| fact.slot).collect())
        .unwrap_or_default();
    let loaded: Vec<u32> = world
        .get_resource::<Messages<GameLoaded>>()
        .map(|messages| loaded_cursor.read(messages).map(|fact| fact.slot).collect())
        .unwrap_or_default();
    if saved.is_empty() && loaded.is_empty() {
        return;
    }
    let game = capture_game(world);
    let clock =
        world.get_resource::<WorldClock>().map(|clock| format!("day {} fraction {:.4}", clock.day, clock.fraction));
    let weather = world
        .get_resource::<WeatherState>()
        .map(|state| format!("{:?} seed {} rolls {}", state.current, state.seed, state.rolls));
    let unlocks = world
        .get_resource::<UnlockState>()
        .map(|unlocks| format!("regions {:?} points {:?}", unlocks.regions, unlocks.points));
    let sites = world.get_resource::<SiteLedger>().map(|ledger| {
        format!("{:?}", ledger.0.iter().map(|(id, record)| (id.to_string(), record.state)).collect::<Vec<_>>())
    });
    let inventory =
        world.get_resource::<Inventory>().map(|inventory| format!("{:?}", inventory.stacks().collect::<Vec<_>>()));
    // After a load the saved spot waits in the arrival override (the region is re-entered first).
    let arrival = world
        .get_resource::<ArrivalOverride>()
        .map(|spot| format!("{} at {:?} (arriving)", spot.region, spot.at.translation));
    let player =
        arrival.or_else(|| game.player.map(|player| format!("{} at {:?}", player.region, player.at.translation)));
    for (what, slots) in [("saved", saved), ("loaded", loaded)] {
        for slot in slots {
            info!(
                "dev saves: {what} slot {slot}: clock {clock:?} | weather {weather:?} | unlocks {unlocks:?} | sites {sites:?} | inventory {inventory:?} | player {player:?}"
            );
        }
    }
}
