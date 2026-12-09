//! Where saves and settings live. One app folder name ([`APP_FOLDER`]) under the platform folders
//! (`dirs::data_local_dir()` for saves, `dirs::config_dir()` for settings), behind injectable resources so tests
//! and dev runs never touch the player's real files.
//!
//! - [`SaveRoot`]: the saves folder (`<data_local>/Sentinel/saves`); slot `n` is `slot_<n>.sav`.
//! - [`SettingsRoot`]: the settings folder (`<config>/Sentinel`); the file is `settings.ron`.
//!
//! Dev builds (`--features dev`): `SENTINEL_DATA_DIR=<folder>` puts both under that folder (`saves/`,
//! `settings.ron`), e.g. a scratch folder under `target/` for runtime checks.

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

use bevy::prelude::*;

/// The game's folder name inside the platform data and config folders.
pub const APP_FOLDER: &str = "Sentinel";
/// The saves sub-folder.
const SAVES_FOLDER: &str = "saves";
/// The settings file name.
pub const SETTINGS_FILE: &str = "settings.ron";
/// Dev override of both roots.
#[cfg(feature = "dev")]
const DATA_DIR_ENV: &str = "SENTINEL_DATA_DIR";

/// The folder save slots are written to (`None`: the platform has no data folder; saving is refused).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SaveRoot(pub Option<PathBuf>);

impl SaveRoot {
    /// The file of `slot`.
    pub fn slot_path(&self, slot: u32) -> Option<PathBuf> {
        self.0.as_ref().map(|root| root.join(format!("slot_{slot}.sav")))
    }
}

/// The folder the settings file is written to (`None`: no config folder; settings stay in memory).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SettingsRoot(pub Option<PathBuf>);

impl SettingsRoot {
    /// The settings file.
    pub fn file(&self) -> Option<PathBuf> {
        self.0.as_ref().map(|root| root.join(SETTINGS_FILE))
    }
}

/// The dev override folder, if set.
fn dev_root() -> Option<PathBuf> {
    #[cfg(feature = "dev")]
    if let Some(folder) = std::env::var_os(DATA_DIR_ENV).filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(folder));
    }
    None
}

impl Default for SaveRoot {
    fn default() -> Self {
        let root = dev_root()
            .or_else(|| dirs::data_local_dir().map(|base| base.join(APP_FOLDER)))
            .map(|base| base.join(SAVES_FOLDER));
        Self(root)
    }
}

impl Default for SettingsRoot {
    fn default() -> Self {
        Self(dev_root().or_else(|| dirs::config_dir().map(|base| base.join(APP_FOLDER))))
    }
}

/// Both roots under one folder.
#[cfg(test)]
pub fn roots_in(folder: &Path) -> (SaveRoot, SettingsRoot) {
    (SaveRoot(Some(folder.join(SAVES_FOLDER))), SettingsRoot(Some(folder.to_path_buf())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_and_settings_paths() {
        let (saves, settings) = roots_in(Path::new("scratch"));
        assert_eq!(saves.slot_path(2), Some(Path::new("scratch").join("saves").join("slot_2.sav")));
        assert_eq!(settings.file(), Some(Path::new("scratch").join("settings.ron")));
        assert_eq!(SaveRoot(None).slot_path(0), None);
        assert_eq!(SettingsRoot(None).file(), None);
    }
}
