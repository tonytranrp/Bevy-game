//! Save policy, from `assets/config/save.ron` (embedded, validated; invalid -> `DataError<SavePolicy>` + the
//! fallback), read by `logic/save`: slot count, autosave slot and triggers, backups per slot, the file size limit.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::WorldDataError;

const SAVE_RON: &str = include_str!("../../../assets/config/save.ron");

/// Most backups a slot may keep.
pub const MAX_BACKUPS: u32 = 10;
/// Smallest allowed file size limit (bytes).
const MIN_FILE_BYTES: u64 = 1024;

/// How the game saves.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct SavePolicy {
    /// Schema version (1).
    pub version: u32,
    /// Slots `0 .. slots`.
    pub slots: u32,
    /// Where autosaves go.
    pub autosave_slot: u32,
    /// Game seconds between autosaves (0 = off).
    pub autosave_interval_secs: f32,
    /// Autosave after each region arrival.
    pub autosave_on_region_entry: bool,
    /// Older versions kept per slot.
    pub backups: u32,
    /// Largest slot file read (bytes).
    pub max_file_bytes: u64,
}

impl EmbeddedData for SavePolicy {
    const NAME: &'static str = "save policy (assets/config/save.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        SAVE_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        let mut bad = |what: &str| errors.push(WorldDataError::BadNumber { what: what.to_owned() });
        if self.slots == 0 {
            bad("slots (at least 1)");
        }
        if self.autosave_slot >= self.slots {
            bad("autosave_slot (< slots)");
        }
        if !(self.autosave_interval_secs.is_finite() && self.autosave_interval_secs >= 0.0) {
            bad("autosave_interval_secs (>= 0)");
        }
        if self.backups > MAX_BACKUPS {
            bad("backups (0..=10)");
        }
        if self.max_file_bytes < MIN_FILE_BYTES {
            bad("max_file_bytes (>= 1024)");
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self {
            version: Self::VERSION,
            slots: 1,
            autosave_slot: 0,
            autosave_interval_secs: 0.0,
            autosave_on_region_entry: false,
            backups: 1,
            max_file_bytes: 16 * 1024 * 1024,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_policy_and_fallback_are_valid_and_each_rule_bites() {
        let good = SavePolicy::embedded().expect("shipped save.ron is valid");
        assert!(SavePolicy::fallback().expect("fallback").validate().is_empty());
        let bad = SavePolicy {
            slots: 0,
            autosave_slot: 0,
            autosave_interval_secs: f32::NAN,
            backups: 11,
            max_file_bytes: 10,
            ..good
        };
        assert_eq!(bad.validate().len(), 5, "{:?}", bad.validate());
    }
}
