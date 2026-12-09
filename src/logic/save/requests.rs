//! The save and load orders and their file jobs.
//!
//! `SaveGameRequested` (one handler, [`handle_save_requests`]): the slot exists (`save.ron` `slots`), the game is
//! in `AppState::InGame` (playing or paused) and there is a save folder; otherwise `SaveRefused`. Accepted slots
//! are queued; [`start_saves`] captures the game (exclusive, so the snapshot is one consistent frame), encodes it
//! and writes it on `IoTaskPool` (crash-safe, `sdk/save/storage/file.rs`). A slot already being written stays
//! queued and is captured again when that write ends, so the newest state always lands last and two writes of
//! one slot never race. [`poll_saves`] sends `GameSaved` after the commit, or `SaveRefused` with the error.
//!
//! `LoadGameRequested` (one handler, [`handle_load_requests`]): the slot exists, no other load runs, the game is
//! in the menu or in the game (not on a loading screen), there is a save folder. Once the slot is not being
//! written ([`start_loads`]), the file is read, verified, migrated and decoded on `IoTaskPool`; a save of a slot
//! being loaded waits for the load. [`finish_loads`] then checks the saved regions against the catalog and
//! applies it (`game.rs`) -> `GameLoaded`, or `LoadRefused` with the reason and the world untouched.
//!
//! Nothing here waits on `Time<Virtual>`: saving and loading work while paused.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{IoTaskPool, Task, block_on};

use crate::events::messages::save::{
    GameLoaded, GameSaved, LoadGameRequested, LoadRefused, SaveGameRequested, SaveRefusal, SaveRefused,
};
use crate::sdk::save::dto::game::{GAME_KIND, GAME_MIGRATIONS, GameSaveV1, decode_payload, encode};
use crate::sdk::save::storage::envelope::open;
use crate::sdk::save::storage::file::{read_first_valid, write_atomic};
use crate::sdk::save::storage::{SaveRoot, StorageError};
use crate::sdk::schedule::AppState;
use crate::sdk::world::RegionCatalog;

use super::game::{apply_game, capture_game, unknown_region};
use crate::sdk::save::SavePolicy;

/// The build's version, written into every file's header (information only).
const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A game save this build can load (the current slot file may become a backup only if this holds: a damaged
/// file or one from a newer build is kept aside instead).
fn is_game_file(bytes: &[u8]) -> bool {
    open(bytes, GAME_KIND)
        .is_ok_and(|(info, payload)| decode_payload(info.payload_version, payload, GAME_MIGRATIONS).is_ok())
}

/// One slot being written.
struct WriteJob {
    slot: u32,
    task: Task<Result<u64, StorageError>>,
}

/// The slot being loaded.
struct LoadJob {
    slot: u32,
    task: Task<Result<(GameSaveV1, Option<u32>), StorageError>>,
}

/// Save and load work in progress. One slot is never read and written at the same time: a load waits for the
/// slot's write to finish, and a save of the slot being loaded waits for the load.
#[derive(Resource, Default)]
pub struct SaveJobs {
    /// Accepted save slots waiting for their capture (each at most once).
    queued: Vec<u32>,
    writing: Vec<WriteJob>,
    /// An accepted load waiting for its slot's write to finish.
    pending_load: Option<u32>,
    loading: Option<LoadJob>,
}

impl SaveJobs {
    /// Whether nothing is queued or running (tests and the dev auto-exit wait for this).
    #[cfg_attr(not(any(test, feature = "dev")), expect(dead_code, reason = "read by the dev auto-exit and the tests"))]
    pub fn is_idle(&self) -> bool {
        self.queued.is_empty() && self.writing.is_empty() && self.pending_load.is_none() && self.loading.is_none()
    }

    /// The slot being loaded (or waiting to be), if any.
    fn load_slot(&self) -> Option<u32> {
        self.pending_load.or(self.loading.as_ref().map(|job| job.slot))
    }

    fn is_writing(&self, slot: u32) -> bool {
        self.writing.iter().any(|job| job.slot == slot)
    }
}

fn state_of(state: Option<&State<AppState>>) -> Option<AppState> {
    state.map(|state| *state.get())
}

/// The single handler of `SaveGameRequested` (see the module doc).
pub(super) fn handle_save_requests(
    mut requests: MessageReader<SaveGameRequested>,
    policy: Res<SavePolicy>,
    root: Res<SaveRoot>,
    state: Option<Res<State<AppState>>>,
    mut jobs: ResMut<SaveJobs>,
    mut refused: MessageWriter<SaveRefused>,
) {
    for request in requests.read() {
        let slot = request.slot;
        let reason = if slot >= policy.slots {
            Some(SaveRefusal::UnknownSlot)
        } else if state_of(state.as_deref()) != Some(AppState::InGame) {
            Some(SaveRefusal::NotNow)
        } else if root.slot_path(slot).is_none() {
            Some(SaveRefusal::Storage(StorageError::NoStorage))
        } else {
            None
        };
        match reason {
            Some(reason) => {
                refused.write(SaveRefused { slot, reason });
            }
            None if !jobs.queued.contains(&slot) => jobs.queued.push(slot),
            None => {}
        }
    }
}

/// Captures and starts the queued saves whose slot is not being written (exclusive: one consistent snapshot).
pub(super) fn start_saves(world: &mut World) {
    let ready: Vec<u32> = {
        let Some(jobs) = world.get_resource::<SaveJobs>() else { return };
        let loading = jobs.load_slot();
        jobs.queued.iter().copied().filter(|slot| !jobs.is_writing(*slot) && loading != Some(*slot)).collect()
    };
    if ready.is_empty() {
        return;
    }
    let (Some(policy), Some(root)) =
        (world.get_resource::<SavePolicy>().cloned(), world.get_resource::<SaveRoot>().cloned())
    else {
        return;
    };
    let save = capture_game(world);
    let encoded = encode(&save, GAME_VERSION);
    for slot in ready {
        if let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() {
            jobs.queued.retain(|queued| *queued != slot);
        }
        let (bytes, path) = match (&encoded, root.slot_path(slot)) {
            (Ok(bytes), Some(path)) => (bytes.clone(), path),
            (Err(error), _) => {
                world.write_message(SaveRefused { slot, reason: SaveRefusal::Storage(error.clone()) });
                continue;
            }
            (_, None) => {
                world.write_message(SaveRefused { slot, reason: SaveRefusal::Storage(StorageError::NoStorage) });
                continue;
            }
        };
        let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
        let task = IoTaskPool::get().spawn(async move {
            write_atomic(&path, &bytes, is_game_file, max_bytes, backups)?;
            Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
        });
        if let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() {
            jobs.writing.push(WriteJob { slot, task });
        }
    }
}

/// Reports finished writes.
pub(super) fn poll_saves(
    mut jobs: ResMut<SaveJobs>,
    mut saved: MessageWriter<GameSaved>,
    mut refused: MessageWriter<SaveRefused>,
) {
    let mut index = 0;
    while let Some(job) = jobs.writing.get_mut(index) {
        let Some(result) = check_ready(&mut job.task) else {
            index += 1;
            continue;
        };
        let slot = job.slot;
        jobs.writing.swap_remove(index);
        match result {
            Ok(bytes) => {
                info!("game saved to slot {slot} ({bytes} bytes)");
                saved.write(GameSaved { slot, bytes });
            }
            Err(error) => {
                warn!("saving slot {slot} failed: {error}");
                refused.write(SaveRefused { slot, reason: SaveRefusal::Storage(error) });
            }
        }
    }
}

/// The single handler of `LoadGameRequested` (see the module doc).
pub(super) fn handle_load_requests(
    mut requests: MessageReader<LoadGameRequested>,
    policy: Res<SavePolicy>,
    root: Res<SaveRoot>,
    state: Option<Res<State<AppState>>>,
    mut jobs: ResMut<SaveJobs>,
    mut refused: MessageWriter<LoadRefused>,
) {
    for request in requests.read() {
        let slot = request.slot;
        let path = root.slot_path(slot);
        let reason = if slot >= policy.slots {
            Some(SaveRefusal::UnknownSlot)
        } else if !matches!(state_of(state.as_deref()), Some(AppState::InGame | AppState::MainMenu)) {
            Some(SaveRefusal::NotNow)
        } else if jobs.load_slot().is_some() {
            Some(SaveRefusal::Busy)
        } else if path.is_none() {
            Some(SaveRefusal::Storage(StorageError::NoStorage))
        } else {
            None
        };
        match reason {
            Some(reason) => {
                refused.write(LoadRefused { slot, reason });
            }
            None => jobs.pending_load = Some(slot),
        }
    }
}

/// Starts the accepted load once its slot is not being written.
pub(super) fn start_loads(policy: Res<SavePolicy>, root: Res<SaveRoot>, mut jobs: ResMut<SaveJobs>) {
    let Some(slot) = jobs.pending_load.filter(|slot| !jobs.is_writing(*slot)) else {
        return;
    };
    jobs.pending_load = None;
    let Some(path) = root.slot_path(slot) else { return };
    let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
    let task = IoTaskPool::get().spawn(async move {
        read_first_valid(&path, GAME_KIND, max_bytes, backups, |info, payload| {
            decode_payload(info.payload_version, payload, GAME_MIGRATIONS)
        })
    });
    jobs.loading = Some(LoadJob { slot, task });
}

/// Applies a finished load (exclusive: the restore replaces world resources).
pub(super) fn finish_loads(world: &mut World) {
    let result = {
        let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() else { return };
        let Some(job) = jobs.loading.as_mut() else { return };
        let Some(result) = check_ready(&mut job.task) else { return };
        let slot = job.slot;
        jobs.loading = None;
        (slot, result)
    };
    let (slot, result) = result;
    let state = state_of(world.get_resource::<State<AppState>>());
    let outcome = result.map_err(SaveRefusal::Storage).and_then(|(save, from_backup)| {
        if !matches!(state, Some(AppState::InGame | AppState::MainMenu)) {
            return Err(SaveRefusal::NotNow);
        }
        if let Some(region) = world.get_resource::<RegionCatalog>().and_then(|catalog| unknown_region(&save, catalog)) {
            return Err(SaveRefusal::UnknownRegion(region));
        }
        Ok((save, from_backup))
    });
    match outcome {
        Ok((save, from_backup)) => {
            apply_game(world, &save);
            if let Some(k) = from_backup {
                warn!("slot {slot} was damaged or missing: loaded its backup {k}");
            } else {
                info!("game loaded from slot {slot}");
            }
            world.write_message(GameLoaded { slot, from_backup });
        }
        Err(reason) => {
            warn!("loading slot {slot} failed: {reason}");
            world.write_message(LoadRefused { slot, reason });
        }
    }
}

/// `Last`, in `OnAppExitSystems`: on `AppExit`, finishes every save that is running or queued (synchronously:
/// the IO threads end with the process, and a dropped task would lose the save without a word).
pub(super) fn finish_saves_on_exit(world: &mut World, mut exits: Local<MessageCursor<AppExit>>) {
    let exiting = world.get_resource::<Messages<AppExit>>().is_some_and(|messages| exits.read(messages).count() > 0);
    if !exiting {
        return;
    }
    let (writing, queued) = match world.get_resource_mut::<SaveJobs>() {
        Some(mut jobs) => (std::mem::take(&mut jobs.writing), std::mem::take(&mut jobs.queued)),
        None => return,
    };
    for job in writing {
        match block_on(job.task) {
            Ok(bytes) => info!("game saved to slot {} on exit ({bytes} bytes)", job.slot),
            Err(error) => warn!("saving slot {} failed on exit: {error}", job.slot),
        }
    }
    if queued.is_empty() {
        return;
    }
    let (Some(policy), Some(root)) =
        (world.get_resource::<SavePolicy>().cloned(), world.get_resource::<SaveRoot>().cloned())
    else {
        return;
    };
    let save = capture_game(world);
    for slot in queued {
        let result = encode(&save, GAME_VERSION).and_then(|bytes| match root.slot_path(slot) {
            Some(path) => write_atomic(&path, &bytes, is_game_file, policy.max_file_bytes, policy.backups),
            None => Err(StorageError::NoStorage),
        });
        match result {
            Ok(()) => info!("game saved to slot {slot} on exit"),
            Err(error) => warn!("saving slot {slot} failed on exit: {error}"),
        }
    }
}
