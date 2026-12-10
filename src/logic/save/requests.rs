//! The save and load orders and their file jobs.
//!
//! `SaveGameRequested` and `AutosaveRequested` (one handler, [`handle_save_requests`]): the slot exists (`save.ron`
//! `slots`; an autosave's slot is chosen by `slots.rs`), the game is in `AppState::InGame` (playing or paused) and
//! there is a save folder; otherwise `SaveRefused`. In the same frame [`start_saves`] captures the game
//! (exclusive, so the snapshot is one consistent frame, taken while the request is valid) and encodes it; the
//! bytes are written on `IoTaskPool` (crash-safe, `sdk/save/storage/file.rs`). A slot already being written keeps
//! its newest bytes queued until that write ends, so the newest state always lands last and two writes of one
//! slot never race; a queued save written later (even after leaving the game, or at exit) is still the state of
//! the moment it was asked for. An autosave checks the slot's owner right before writing and never overwrites
//! another game (`SaveRefusal::OtherGame`). [`poll_saves`] sends `GameSaved` after the commit, or `SaveRefused`
//! with the error.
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

use std::path::Path;

use crate::events::messages::save::{
    AutosaveRefused, AutosaveRequested, GameLoaded, GameSaved, LoadGameRequested, LoadRefused, SaveGameRequested,
    SaveRefusal, SaveRefused,
};
use crate::sdk::save::dto::game::{
    GAME_KIND, GAME_MIGRATIONS, GameId, GameSaveV2, SlotOwner, decode_payload, encode, inspect_slot,
};
use crate::sdk::save::storage::envelope::open;
use crate::sdk::save::storage::file::{read_first_valid, write_atomic};
use crate::sdk::save::storage::{SaveRoot, StorageError};
use crate::sdk::schedule::AppState;
use crate::sdk::world::{RegionCatalog, RegionId};

use super::game::{apply_game, capture_game, unknown_region};
use super::slots::{SaveSession, SlotDirectory, autosave_slot};
use crate::sdk::save::SavePolicy;

/// The build's version, written into every file's header (information only).
const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A game save this build can load (the current slot file may become a backup only if this holds: a damaged
/// file or one from a newer build is kept aside instead).
fn is_game_file(bytes: &[u8]) -> bool {
    open(bytes, GAME_KIND)
        .is_ok_and(|(info, payload)| decode_payload(info.payload_version, payload, GAME_MIGRATIONS).is_ok())
}

/// An accepted save, captured by [`start_saves`] in the same frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Accepted {
    slot: u32,
    /// Autosaves: write only if the slot is empty or holds this game.
    guard: Option<GameId>,
    /// An autosave (refusals become `AutosaveRefused`, without a slot).
    autosave: bool,
}

/// A captured save waiting for its slot (the newest bytes per slot).
struct Queued {
    slot: u32,
    game_id: GameId,
    /// Where the player was (the slot list shows it).
    region: Option<RegionId>,
    guard: Option<GameId>,
    autosave: bool,
    bytes: Vec<u8>,
}

/// One slot being written.
struct WriteJob {
    slot: u32,
    game_id: GameId,
    region: Option<RegionId>,
    autosave: bool,
    task: Task<Result<u64, SaveRefusal>>,
}

/// The slot being loaded.
struct LoadJob {
    slot: u32,
    task: Task<Result<(GameSaveV2, Option<u32>), StorageError>>,
}

/// Save and load work in progress. One slot is never read and written at the same time: a load waits for the
/// slot's write to finish, and a save of the slot being loaded waits for the load.
#[derive(Resource, Default)]
pub struct SaveJobs {
    /// Saves accepted this frame, captured by [`start_saves`].
    accepted: Vec<Accepted>,
    /// Captured saves waiting for their slot (each slot at most once).
    queued: Vec<Queued>,
    writing: Vec<WriteJob>,
    /// An accepted load waiting for its slot's write to finish.
    pending_load: Option<u32>,
    loading: Option<LoadJob>,
}

impl SaveJobs {
    /// Whether nothing is queued or running (tests and the dev auto-exit wait for this).
    #[cfg_attr(not(any(test, feature = "dev")), expect(dead_code, reason = "read by the dev auto-exit and the tests"))]
    pub fn is_idle(&self) -> bool {
        self.accepted.is_empty()
            && self.queued.is_empty()
            && self.writing.is_empty()
            && self.pending_load.is_none()
            && self.loading.is_none()
    }

    /// Whether a load is accepted or running (Play waits for it: "continue" must land before the world is entered).
    pub fn is_loading(&self) -> bool {
        self.load_slot().is_some()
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

/// Why a save of `slot` cannot be accepted now, if it cannot.
fn save_refusal(slot: u32, policy: &SavePolicy, root: &SaveRoot, state: Option<AppState>) -> Option<SaveRefusal> {
    if slot >= policy.slots {
        Some(SaveRefusal::UnknownSlot)
    } else if state != Some(AppState::InGame) {
        Some(SaveRefusal::NotNow)
    } else if root.slot_path(slot).is_none() {
        Some(SaveRefusal::Storage(StorageError::NoStorage))
    } else {
        None
    }
}

/// The single handler of `SaveGameRequested` and `AutosaveRequested` (see the module doc).
pub(super) fn handle_save_requests(
    mut requests: MessageReader<SaveGameRequested>,
    mut autosaves: MessageReader<AutosaveRequested>,
    policy: Res<SavePolicy>,
    root: Res<SaveRoot>,
    state: Option<Res<State<AppState>>>,
    directory: Res<SlotDirectory>,
    mut session: ResMut<SaveSession>,
    mut jobs: ResMut<SaveJobs>,
    mut refused: MessageWriter<SaveRefused>,
    mut autosave_refused: MessageWriter<AutosaveRefused>,
) {
    let state = state_of(state.as_deref());
    let mut accept = |slot: u32, guard: Option<GameId>, autosave: bool, jobs: &mut SaveJobs| {
        if let Some(reason) = save_refusal(slot, &policy, &root, state) {
            if autosave {
                autosave_refused.write(AutosaveRefused { reason });
            } else {
                refused.write(SaveRefused { slot, reason });
            }
            return;
        }
        match jobs.accepted.iter_mut().find(|accepted| accepted.slot == slot) {
            // A manual save of the same slot in the same frame drops the guard (same bytes, the player's choice).
            Some(accepted) => {
                accepted.guard = accepted.guard.and(guard);
                accepted.autosave &= autosave;
            }
            None => jobs.accepted.push(Accepted { slot, guard, autosave }),
        }
    };
    for request in requests.read() {
        accept(request.slot, None, false, &mut jobs);
    }
    if autosaves.read().count() == 0 {
        return;
    }
    let game = session.game_id;
    let slot_count = usize::try_from(policy.slots).unwrap_or(usize::MAX);
    let takeover = session.explicit_new_game;
    let slot = session.autosave_slot.or_else(|| {
        let slot = directory.owners().filter(|_| !directory.is_scanning()).and_then(|owners| {
            autosave_slot(owners.get(..slot_count).unwrap_or(owners), game, policy.autosave_slot, takeover)
        });
        session.autosave_slot = slot;
        slot
    });
    if let Some(slot) = slot {
        // The one unguarded autosave: an explicit new game taking the oldest save's slot (`slots.rs`).
        let foreign = directory
            .owners()
            .and_then(|owners| owners.get(usize::try_from(slot).unwrap_or(usize::MAX)))
            .is_some_and(|owner| matches!(owner, SlotOwner::Game { game_id, .. } if *game_id != game));
        let guard = if foreign && takeover { None } else { Some(game) };
        accept(slot, guard, true, &mut jobs);
    } else {
        let reason = if directory.owners().is_none() || directory.is_scanning() || state != Some(AppState::InGame) {
            SaveRefusal::NotNow
        } else {
            SaveRefusal::NoFreeSlot
        };
        autosave_refused.write(AutosaveRefused { reason });
    }
}

/// Writes `bytes` to `path` (blocking). With a `guard`, only if the slot is empty or holds that game.
fn commit(path: &Path, bytes: &[u8], guard: Option<GameId>, max_bytes: u64, backups: u32) -> Result<u64, SaveRefusal> {
    if let Some(game) = guard {
        match inspect_slot(path, max_bytes, backups) {
            SlotOwner::Empty => {}
            SlotOwner::Game { game_id, .. } if game_id == game => {}
            SlotOwner::Game { .. } => return Err(SaveRefusal::OtherGame),
            SlotOwner::Unknown(error) => return Err(SaveRefusal::Storage(error)),
        }
    }
    write_atomic(path, bytes, is_game_file, max_bytes, backups).map_err(SaveRefusal::Storage)?;
    Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
}

/// Captures this frame's accepted saves (exclusive: one consistent snapshot) and starts every queued save whose
/// slot is free.
pub(super) fn start_saves(world: &mut World) {
    let accepted = world.get_resource_mut::<SaveJobs>().map(|mut jobs| std::mem::take(&mut jobs.accepted));
    if let Some(accepted) = accepted.filter(|accepted| !accepted.is_empty()) {
        let save = capture_game(world);
        match encode(&save, GAME_VERSION) {
            Ok(bytes) => {
                if let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() {
                    for Accepted { slot, guard, autosave } in accepted {
                        let entry = Queued {
                            slot,
                            game_id: save.game_id,
                            region: save.player.as_ref().map(|player| player.region.clone()),
                            guard,
                            autosave,
                            bytes: bytes.clone(),
                        };
                        match jobs.queued.iter_mut().find(|queued| queued.slot == slot) {
                            // The newest bytes win; a manual save in the queue keeps the slot unguarded.
                            Some(queued) => {
                                *queued = Queued {
                                    guard: queued.guard.and(guard),
                                    autosave: queued.autosave && autosave,
                                    ..entry
                                };
                            }
                            None => jobs.queued.push(entry),
                        }
                    }
                }
            }
            Err(error) => {
                for Accepted { slot, .. } in accepted {
                    world.write_message(SaveRefused { slot, reason: SaveRefusal::Storage(error.clone()) });
                }
            }
        }
    }
    let ready: Vec<Queued> = {
        let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() else { return };
        let loading = jobs.load_slot();
        let busy: Vec<u32> = jobs.writing.iter().map(|job| job.slot).chain(loading).collect();
        let (ready, waiting): (Vec<Queued>, Vec<Queued>) =
            std::mem::take(&mut jobs.queued).into_iter().partition(|queued| !busy.contains(&queued.slot));
        jobs.queued = waiting;
        ready
    };
    if ready.is_empty() {
        return;
    }
    let (Some(policy), Some(root)) =
        (world.get_resource::<SavePolicy>().cloned(), world.get_resource::<SaveRoot>().cloned())
    else {
        return;
    };
    for Queued { slot, game_id, region, guard, autosave, bytes } in ready {
        let Some(path) = root.slot_path(slot) else {
            world.write_message(SaveRefused { slot, reason: SaveRefusal::Storage(StorageError::NoStorage) });
            continue;
        };
        let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
        let task = IoTaskPool::get().spawn(async move { commit(&path, &bytes, guard, max_bytes, backups) });
        if let Some(mut jobs) = world.get_resource_mut::<SaveJobs>() {
            jobs.writing.push(WriteJob { slot, game_id, region, autosave, task });
        }
    }
}

/// Reports finished writes and keeps the slot directory up to date (a refused autosave rescans it).
pub(super) fn poll_saves(
    mut jobs: ResMut<SaveJobs>,
    root: Res<SaveRoot>,
    policy: Res<SavePolicy>,
    mut directory: ResMut<SlotDirectory>,
    mut session: ResMut<SaveSession>,
    mut saved: MessageWriter<GameSaved>,
    mut refused: MessageWriter<SaveRefused>,
    mut autosave_refused: MessageWriter<AutosaveRefused>,
) {
    let mut index = 0;
    while let Some(job) = jobs.writing.get_mut(index) {
        let Some(result) = check_ready(&mut job.task) else {
            index += 1;
            continue;
        };
        let (slot, game_id, autosave, region) = (job.slot, job.game_id, job.autosave, job.region.clone());
        jobs.writing.swap_remove(index);
        match result {
            Ok(bytes) => {
                info!("game saved to slot {slot} ({bytes} bytes)");
                directory
                    .record(slot, SlotOwner::Game { game_id, saved_at: Some(std::time::SystemTime::now()), region });
                saved.write(GameSaved { slot, bytes });
            }
            Err(reason) => {
                warn!("saving slot {slot} failed: {reason}");
                if reason == SaveRefusal::OtherGame {
                    // The folder changed under us: choose the autosave slot again from a fresh scan.
                    session.autosave_slot = None;
                    directory.rescan(&root, &policy);
                }
                if autosave {
                    autosave_refused.write(AutosaveRefused { reason });
                } else {
                    refused.write(SaveRefused { slot, reason });
                }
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
            if let Some(mut session) = world.get_resource_mut::<SaveSession>() {
                session.continued_from = Some(slot);
                session.explicit_new_game = false;
                session.continuing = None;
            }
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
/// the IO threads end with the process, and a dropped task would lose the save without a word). Queued saves
/// write the bytes captured when they were asked for.
pub(super) fn finish_saves_on_exit(world: &mut World, mut exits: Local<MessageCursor<AppExit>>) {
    let exiting = world.get_resource::<Messages<AppExit>>().is_some_and(|messages| exits.read(messages).count() > 0);
    if !exiting {
        return;
    }
    // Saves accepted this frame were captured by `start_saves` (Update runs before Last); only queued bytes and
    // running writes are left, and nothing is captured here (the game may already be gone).
    let (writing, queued) = match world.get_resource_mut::<SaveJobs>() {
        Some(mut jobs) => (std::mem::take(&mut jobs.writing), std::mem::take(&mut jobs.queued)),
        None => return,
    };
    for job in writing {
        match block_on(job.task) {
            Ok(bytes) => info!("game saved to slot {} on exit ({bytes} bytes)", job.slot),
            Err(reason) => warn!("saving slot {} failed on exit: {reason}", job.slot),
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
    for Queued { slot, guard, bytes, .. } in queued {
        let result = match root.slot_path(slot) {
            Some(path) => commit(&path, &bytes, guard, policy.max_file_bytes, policy.backups),
            None => Err(SaveRefusal::Storage(StorageError::NoStorage)),
        };
        match result {
            Ok(bytes) => info!("game saved to slot {slot} on exit ({bytes} bytes)"),
            Err(reason) => warn!("saving slot {slot} failed on exit: {reason}"),
        }
    }
}
