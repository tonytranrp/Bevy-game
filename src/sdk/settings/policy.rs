//! Settings persistence policy, from `assets/config/settings.ron` (embedded, validated; invalid ->
//! `DataError<SettingsPolicy>` + the fallback), read by `logic/settings`: debounce, polling, retries, backups,
//! size limit.

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::EmbeddedData;
use crate::sdk::world::validate::{WorldDataError, check_positive};

const SETTINGS_RON: &str = include_str!("../../../assets/config/settings.ron");

/// Most backups of the settings file.
const MAX_BACKUPS: u32 = 10;
/// Most retries of one failed write.
const MAX_RETRIES: u32 = 20;
/// Smallest allowed file size limit (bytes).
const MIN_FILE_BYTES: u64 = 1024;

/// How settings are written.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct SettingsPolicy {
    /// Schema version (1).
    pub version: u32,
    /// Real seconds after the last change before the file is written.
    pub debounce_secs: f32,
    /// Real seconds between comparisons of the live settings with the file.
    pub poll_secs: f32,
    /// Real seconds before the first retry of a failed write (each next retry waits twice as long).
    pub retry_secs: f32,
    /// Retries of one failed write before waiting for the next change (the exit flush always tries once more).
    pub max_retries: u32,
    /// Older versions kept.
    pub backups: u32,
    /// Largest settings file read (bytes).
    pub max_file_bytes: u64,
}

impl EmbeddedData for SettingsPolicy {
    const NAME: &'static str = "settings policy (assets/config/settings.ron)";
    const VERSION: u32 = 1;

    fn embedded_text() -> &'static str {
        SETTINGS_RON
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn validate(&self) -> Vec<WorldDataError> {
        let mut errors = Vec::new();
        check_positive(&mut errors, "debounce_secs", self.debounce_secs);
        check_positive(&mut errors, "poll_secs", self.poll_secs);
        check_positive(&mut errors, "retry_secs", self.retry_secs);
        if self.max_retries > MAX_RETRIES {
            errors.push(WorldDataError::BadNumber { what: "max_retries (0..=20)".to_owned() });
        }
        if self.backups > MAX_BACKUPS {
            errors.push(WorldDataError::BadNumber { what: "backups (0..=10)".to_owned() });
        }
        if self.max_file_bytes < MIN_FILE_BYTES {
            errors.push(WorldDataError::BadNumber { what: "max_file_bytes (>= 1024)".to_owned() });
        }
        errors
    }

    fn fallback() -> Option<Self> {
        Some(Self {
            version: Self::VERSION,
            debounce_secs: 0.5,
            poll_secs: 0.25,
            retry_secs: 2.0,
            max_retries: 5,
            backups: 1,
            max_file_bytes: 256 * 1024,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_policy_and_fallback_are_valid_and_each_rule_bites() {
        let good = SettingsPolicy::embedded().expect("shipped settings.ron is valid");
        assert!(SettingsPolicy::fallback().expect("fallback").validate().is_empty());
        let bad = SettingsPolicy {
            debounce_secs: 0.0,
            poll_secs: f32::NAN,
            retry_secs: -1.0,
            max_retries: 21,
            backups: 11,
            max_file_bytes: 5,
            ..good
        };
        assert_eq!(bad.validate().len(), 6);
    }
}
