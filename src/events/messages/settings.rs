//! User settings: change one setting; the file is loaded at startup and written (debounced) after changes.
//!
//! Orders (one handler each):
//! - `ChangeSettingRequested` -> `logic::settings::change::handle_change_setting`. `key` is `<section>.<field>` of a
//!   registered settings section (`camera.fov_deg`, `accessibility.reduced_motion`, `graphics.profile`, ...),
//!   `value` a RON literal of the field's type (`72.0`, `true`, `Low`, `Some(Smaa)`). Out-of-range values are
//!   refused, not clamped.
//!
//! Facts: `SettingsChanged` (the file was written with the current settings), `SettingRefused`,
//! `SettingsFileProblem` (the file or a section of it could not be used at startup: defaults kept),
//! `SettingsSaveFailed`.

use bevy::prelude::*;

pub use crate::sdk::save::storage::StorageError;
pub use crate::sdk::settings::registry::FieldError;

/// Order: change one setting.
#[derive(Message, Debug, Clone)]
pub struct ChangeSettingRequested {
    pub key: String,
    pub value: String,
}

/// Fact: settings changed and were saved.
#[derive(Message, Debug, Clone, Copy)]
pub struct SettingsChanged;

/// Why a `ChangeSettingRequested` was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingRefusal {
    /// The key is not `<section>.<field>`.
    BadKey,
    /// No registered section has that name.
    UnknownSection,
    /// The section refused the field or value.
    Field(FieldError),
}

impl std::fmt::Display for SettingRefusal {
    /// Short player-facing text (sentence case, no trailing period).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadKey => f.write_str("the name is not section.field"),
            Self::UnknownSection => f.write_str("there is no such settings group"),
            Self::Field(error) => write!(f, "{error}"),
        }
    }
}

/// Fact: a `ChangeSettingRequested` was refused; nothing changed.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SettingRefused {
    pub key: String,
    pub reason: SettingRefusal,
}

/// Fact: at startup the settings file (`section: None`) or one section could not be used; the defaults stay.
/// A damaged file is never overwritten: it is kept as `kept_as`.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SettingsFileProblem {
    pub section: Option<String>,
    pub reason: String,
    pub kept_as: Option<String>,
}

/// Fact: writing the settings file failed (the settings stay as they are in memory; the next change retries).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SettingsSaveFailed {
    pub reason: StorageError,
}
