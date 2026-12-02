//! User settings (planned).

use bevy::prelude::*;

/// Order: change one setting.
#[derive(Message, Debug, Clone)]
pub struct ChangeSetting {
    pub key: String,
    pub value: String,
}

/// Fact: settings changed and were saved.
#[derive(Message, Debug, Clone, Copy)]
pub struct SettingsChanged;
