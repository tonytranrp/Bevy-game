//! Save games: save and load a slot.
//!
//! Orders (one handler each):
//! - `SaveGameRequested` -> `logic::save::requests::handle_save_requests`;
//! - `AutosaveRequested` -> `logic::save::requests::handle_save_requests`;
//! - `LoadGameRequested` -> `logic::save::requests::handle_load_requests`;
//! - `NewGameRequested` -> `logic::save::new_game::handle_new_game_requests`.
//!
//! Every save carries the id of the game it belongs to. An autosave only writes a slot that is empty or holds
//! the same game, so starting a new game never overwrites (or rotates away) another game's save; a manual
//! save writes the slot the player chose.
//!
//! Facts: `GameSaved`, `GameLoaded` (only after the disk commit / the world restore really happened),
//! `SaveRefused`, `AutosaveRefused`, `LoadRefused` (with the reason; nothing changed). The file work runs on the IO task pool, so a
//! fact can arrive a few frames after its order; saving works while paused.

use bevy::prelude::*;

pub use crate::sdk::save::storage::StorageError;
pub use crate::sdk::world::RegionId;

/// Order: write the current game to `slot` (autosaves use the configured autosave slot).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveGameRequested {
    pub slot: u32,
}

/// Order: autosave the current game. The slot is chosen by the save rules: the configured autosave slot when it
/// is empty or already holds this game, else a slot of this game, else the first empty slot; with none of these
/// the autosave is refused (`SaveRefusal::NoFreeSlot`).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutosaveRequested;

/// Fact: an autosave was refused or failed (no slot named: the rules chose it, or none was free); nothing was
/// overwritten.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRefused {
    pub reason: SaveRefusal,
}

/// Order: load `slot` (in the game: the saved region is re-entered and the player put back; in the menu: the
/// next "Entering the world" goes there).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadGameRequested {
    pub slot: u32,
}

/// Order: start a new game instead of continuing the loaded one (main menu only): a fresh game, the world of a
/// new game, the next "Entering the world" at the start region. -> `NewGameStarted` or `NewGameRefused`.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NewGameRequested;

/// Fact: a new game was started (the world is a new game's; the previous game's saves are untouched).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NewGameStarted;

/// Fact: a new game order was refused (not in the main menu, or a load is running); nothing changed.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct NewGameRefused {
    pub reason: SaveRefusal,
}

/// Why a save or load order was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveRefusal {
    /// The slot number is outside the configured slots (`save.ron`).
    UnknownSlot,
    /// Not possible in this state (saving: only in the game; loading: not during a loading screen).
    NotNow,
    /// Another load is still running.
    Busy,
    /// The saved region is not in the region catalog (removed or renamed content).
    UnknownRegion(RegionId),
    /// The storage failed (missing, damaged, newer, disk error, no folder).
    Storage(StorageError),
    /// Autosave: every slot holds another game's save (nothing was overwritten).
    NoFreeSlot,
    /// Autosave: the slot holds another game's save now (it changed on disk; nothing was overwritten).
    OtherGame,
}

impl std::fmt::Display for SaveRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownSlot => f.write_str("there is no such slot"),
            Self::NotNow => f.write_str("not possible right now"),
            Self::Busy => f.write_str("another load is still running"),
            Self::UnknownRegion(region) => write!(f, "its region {region} no longer exists"),
            Self::Storage(error) => write!(f, "{error}"),
            Self::NoFreeSlot => f.write_str("every slot holds another game"),
            Self::OtherGame => f.write_str("the slot holds another game"),
        }
    }
}

/// Fact: `slot` was written to disk (`bytes` long). Sent after the commit, never before.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSaved {
    pub slot: u32,
    pub bytes: u64,
}

/// Fact: `slot` was loaded and the world restored. `from_backup` is `Some(k)` when the slot file was damaged
/// or missing and backup `k` was used instead.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameLoaded {
    pub slot: u32,
    pub from_backup: Option<u32>,
}

/// Fact: a save order was refused or failed; the slot file is unchanged.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SaveRefused {
    pub slot: u32,
    pub reason: SaveRefusal,
}

/// Fact: a load order was refused or failed; the world is unchanged.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct LoadRefused {
    pub slot: u32,
    pub reason: SaveRefusal,
}
