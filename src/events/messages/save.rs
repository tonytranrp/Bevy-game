//! Save games: save and load a slot.
//!
//! Orders (one handler each):
//! - `SaveGameRequested` -> `logic::save::requests::handle_save_requests`;
//! - `LoadGameRequested` -> `logic::save::requests::handle_load_requests`.
//!
//! Facts: `GameSaved`, `GameLoaded` (only after the disk commit / the world restore really happened),
//! `SaveRefused`, `LoadRefused` (with the reason; nothing changed). The file work runs on the IO task pool, so a
//! fact can arrive a few frames after its order; saving works while paused.

use bevy::prelude::*;

pub use crate::sdk::save::storage::StorageError;
pub use crate::sdk::world::RegionId;

/// Order: write the current game to `slot` (autosaves use the configured autosave slot).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveGameRequested {
    pub slot: u32,
}

/// Order: load `slot` (in the game: the saved region is re-entered and the player put back; in the menu: the
/// next "Entering the world" goes there).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadGameRequested {
    pub slot: u32,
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
