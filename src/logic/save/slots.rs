//! Which game this session plays and who owns each slot, so a save is never lost silently (review F1).
//!
//! - [`SaveSession`]: the current game's [`GameId`] (a fresh one at launch = a new game; a load adopts the
//!   save's id; `new_game.rs` makes a fresh one on the player's "New game"), the slot its autosaves go to once
//!   chosen, the slot it continued from (shown in the hub) and whether the player chose a new game explicitly.
//! - [`SlotDirectory`]: who owns each slot ([`SlotOwner`]), scanned once on the IO task pool at startup and kept
//!   up to date by this session's own writes (a refused autosave rescans).
//! - [`autosave_slot`]: the autosave rule: the configured autosave slot when it is empty or holds this game, else
//!   the lowest slot of this game, else the lowest empty slot, else none (refused with `NoFreeSlot`). An autosave
//!   therefore never overwrites, and never rotates into its backups, another game's save. The write task checks
//!   the slot's owner again right before writing (the folder may have changed since the scan). One exception, the
//!   player's own choice: after an explicit "New game" with every slot taken, the slot with the oldest save is
//!   reused (the takeover write is unguarded once; that slot is this game's from then on).
//! - [`continue_latest_save`]: "Play = continue": on the first visit of the main menu in a session that has not
//!   played or loaded yet, the newest save (by file time) is loaded, so Play continues it; without any save Play
//!   starts a new game. Dev builds (`--features dev`) skip this unless `SENTINEL_CONTINUE=1`, so automated runs
//!   always start at the start region. The hub shows "Continue: slot <n>" and a NEW GAME button
//!   (`NewGameRequested`, `new_game.rs`).

use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{IoTaskPool, Task};

use crate::events::messages::save::{LoadGameRequested, LoadRefused};
use crate::sdk::save::SavePolicy;
use crate::sdk::save::dto::game::{GameId, SlotOwner, inspect_slot};
use crate::sdk::save::storage::SaveRoot;

use super::autosave::AutosaveGate;

/// The current game (see the module doc).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SaveSession {
    /// The game this session plays (written into every save).
    pub game_id: GameId,
    /// The slot this game autosaves to, once chosen.
    pub autosave_slot: Option<u32>,
    /// The first menu visit still has to decide whether to continue the newest save.
    pub continue_pending: bool,
    /// The slot the current game was loaded from (`None`: a new game).
    pub continued_from: Option<u32>,
    /// The player chose "New game" (may reuse the oldest slot when every slot is taken, see the module doc).
    pub explicit_new_game: bool,
    /// Dev builds without `SENTINEL_CONTINUE`: play on under the newest save's game id (`dev.rs`, review R2-2).
    pub keep_newest_id: bool,
    /// The slot a "continue" load is running for (a refusal tries the next newest save).
    pub continuing: Option<u32>,
    /// Slots whose "continue" load was refused this session (damaged since the scan, unknown region, ...).
    pub continue_failed: Vec<u32>,
}

impl Default for SaveSession {
    fn default() -> Self {
        Self {
            game_id: GameId::fresh(),
            autosave_slot: None,
            continue_pending: true,
            continued_from: None,
            explicit_new_game: false,
            keep_newest_id: false,
            continuing: None,
            continue_failed: Vec::new(),
        }
    }
}

impl SaveSession {
    /// Whether the "continue the newest save" decision or its load is still running (Play waits, R2-3).
    pub fn is_deciding(&self) -> bool {
        self.continue_pending || self.continuing.is_some()
    }

    /// Adopts a loaded save's game (its autosave slot is chosen again).
    pub fn adopt(&mut self, game_id: GameId) {
        if self.game_id != game_id {
            self.game_id = game_id;
            self.autosave_slot = None;
        }
    }
}

/// Who owns each slot (see the module doc).
#[derive(Resource, Default)]
pub struct SlotDirectory {
    /// One entry per slot (`None` until the first scan finished).
    owners: Option<Vec<SlotOwner>>,
    scan: Option<Task<Vec<SlotOwner>>>,
}

impl SlotDirectory {
    /// The owners, once scanned.
    pub fn owners(&self) -> Option<&[SlotOwner]> {
        self.owners.as_deref()
    }

    /// Whether a scan is running.
    pub fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    /// Records this session's own successful write.
    pub fn record(&mut self, slot: u32, owner: SlotOwner) {
        if let Some(entry) = self.owners.as_mut().and_then(|owners| owners.get_mut(slot_index(slot))) {
            *entry = owner;
        }
    }

    /// Starts a scan of every slot (blocking reads on the IO task pool); a running scan is replaced.
    pub fn rescan(&mut self, root: &SaveRoot, policy: &SavePolicy) {
        let paths: Vec<_> = (0..policy.slots).map(|slot| root.slot_path(slot)).collect();
        let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
        self.scan = Some(IoTaskPool::get().spawn(async move {
            paths
                .into_iter()
                .map(|path| path.map_or(SlotOwner::Empty, |path| inspect_slot(&path, max_bytes, backups)))
                .collect()
        }));
    }
}

fn slot_index(slot: u32) -> usize {
    usize::try_from(slot).unwrap_or(usize::MAX)
}

/// The autosave rule of the module doc (`None`: every slot holds another game, or one cannot be judged).
/// `takeover`: an explicit new game may take the slot with the oldest save when nothing else is free.
pub fn autosave_slot(owners: &[SlotOwner], game: GameId, preferred: u32, takeover: bool) -> Option<u32> {
    let mine = |owner: &SlotOwner| matches!(owner, SlotOwner::Game { game_id, .. } if *game_id == game);
    let slots = || (0u32..).zip(owners);
    let preferred_ok = owners.get(slot_index(preferred)).is_some_and(|owner| mine(owner) || *owner == SlotOwner::Empty);
    if preferred_ok {
        return Some(preferred);
    }
    slots()
        .find(|(_, owner)| mine(owner))
        .or_else(|| slots().find(|(_, owner)| **owner == SlotOwner::Empty))
        .map(|(slot, _)| slot)
        .or_else(|| takeover.then(|| oldest_save(owners)).flatten())
}

/// The slot holding the oldest save (a save without a file time counts as oldest; the lowest slot on a tie).
fn oldest_save(owners: &[SlotOwner]) -> Option<u32> {
    (0u32..)
        .zip(owners)
        .filter_map(|(slot, owner)| match owner {
            SlotOwner::Game { saved_at, .. } => Some((slot, *saved_at)),
            SlotOwner::Empty | SlotOwner::Unknown(_) => None,
        })
        .min_by_key(|(_, saved_at)| *saved_at)
        .map(|(slot, _)| slot)
}

/// The slot holding the newest save (by file time; the lowest slot on a tie or without times).
pub fn newest_save(owners: &[SlotOwner]) -> Option<u32> {
    (0u32..)
        .zip(owners)
        .filter_map(|(slot, owner)| match owner {
            SlotOwner::Game { saved_at, .. } => Some((slot, *saved_at)),
            SlotOwner::Empty | SlotOwner::Unknown(_) => None,
        })
        .fold(None, |best: Option<(u32, Option<std::time::SystemTime>)>, (slot, at)| match best {
            Some((_, best_at)) if at <= best_at => best,
            _ => Some((slot, at)),
        })
        .map(|(slot, _)| slot)
}

/// `Startup`: the first scan.
pub(super) fn start_scan(root: Res<SaveRoot>, policy: Res<SavePolicy>, mut directory: ResMut<SlotDirectory>) {
    directory.rescan(&root, &policy);
}

/// Takes a finished scan.
pub(super) fn poll_scan(mut directory: ResMut<SlotDirectory>) {
    let Some(task) = directory.scan.as_mut() else { return };
    let Some(owners) = check_ready(task) else { return };
    directory.scan = None;
    info!("save slots: {owners:?}");
    directory.owners = Some(owners);
}

/// `AppState::MainMenu`: "Play = continue" (see the module doc). Decides once per session.
pub(super) fn continue_latest_save(
    directory: Res<SlotDirectory>,
    gate: Res<AutosaveGate>,
    mut session: ResMut<SaveSession>,
    mut loads: MessageWriter<LoadGameRequested>,
) {
    if !session.continue_pending {
        return;
    }
    if gate.arrivals > 0 || gate.loaded {
        // This session already played or loaded: its game is the one in memory.
        session.continue_pending = false;
        return;
    }
    let Some(owners) = directory.owners().filter(|_| !directory.is_scanning()) else { return };
    session.continue_pending = false;
    continue_from(&mut session, owners, &mut loads);
}

/// Loads the newest save not yet refused this session (`continuing`), or gives up (a new game).
fn continue_from(session: &mut SaveSession, owners: &[SlotOwner], loads: &mut MessageWriter<LoadGameRequested>) {
    let candidates: Vec<SlotOwner> = (0u32..)
        .zip(owners)
        .map(|(slot, owner)| if session.continue_failed.contains(&slot) { SlotOwner::Empty } else { owner.clone() })
        .collect();
    session.continuing = newest_save(&candidates);
    if let Some(slot) = session.continuing {
        info!("continuing the newest save: slot {slot}");
        loads.write(LoadGameRequested { slot });
    } else {
        info!("no save to continue: a new game");
    }
}

/// A "continue" load was refused (the file changed since the scan, its region was removed, ...): try the next
/// newest save, so one bad file does not turn the session into a new game while older saves load fine.
pub(super) fn continue_after_refusal(
    mut refused: MessageReader<LoadRefused>,
    directory: Res<SlotDirectory>,
    mut session: ResMut<SaveSession>,
    mut loads: MessageWriter<LoadGameRequested>,
) {
    for refusal in refused.read() {
        if session.continuing != Some(refusal.slot) {
            continue;
        }
        warn!("continuing slot {} failed ({}): trying the next newest save", refusal.slot, refusal.reason);
        session.continue_failed.push(refusal.slot);
        match directory.owners() {
            Some(owners) => continue_from(&mut session, owners, &mut loads),
            None => session.continuing = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    fn game(id: u64, secs: u64) -> SlotOwner {
        SlotOwner::Game {
            game_id: GameId(id),
            saved_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
            region: None,
        }
    }

    #[test]
    fn autosaves_never_take_another_games_slot() {
        let other = || game(5, 10);
        let unknown = || SlotOwner::Unknown(crate::sdk::save::storage::StorageError::NotFound);
        let me = GameId(9);
        assert_eq!(autosave_slot(&[SlotOwner::Empty, SlotOwner::Empty], me, 0, false), Some(0), "the configured slot");
        assert_eq!(autosave_slot(&[game(9, 1), SlotOwner::Empty], me, 0, false), Some(0), "its own slot");
        assert_eq!(autosave_slot(&[other(), SlotOwner::Empty, game(9, 1)], me, 0, false), Some(2), "this game's slot");
        assert_eq!(autosave_slot(&[other(), unknown(), SlotOwner::Empty], me, 0, false), Some(2), "the first empty");
        assert_eq!(autosave_slot(&[other(), unknown(), other()], me, 0, false), None, "never another game's slot");
        assert_eq!(autosave_slot(&[], me, 0, false), None);
        // An explicit new game takes the oldest save when everything is taken, never an unknown file.
        assert_eq!(autosave_slot(&[game(5, 30), unknown(), game(6, 10), game(7, 20)], me, 0, true), Some(2));
        assert_eq!(autosave_slot(&[game(5, 30), SlotOwner::Empty], me, 0, true), Some(1), "free slots first");
        assert_eq!(autosave_slot(&[unknown()], me, 0, true), None);
    }

    #[test]
    fn the_newest_save_is_continued() {
        assert_eq!(newest_save(&[SlotOwner::Empty, game(1, 5), game(2, 9), game(3, 7)]), Some(2));
        assert_eq!(newest_save(&[game(1, 5), game(2, 5)]), Some(0), "a tie keeps the lowest slot");
        assert_eq!(newest_save(&[SlotOwner::Empty]), None);
        let timeless = SlotOwner::Game { game_id: GameId(1), saved_at: None, region: None };
        assert_eq!(newest_save(&[SlotOwner::Empty, timeless, game(2, 1)]), Some(2));
    }
}
