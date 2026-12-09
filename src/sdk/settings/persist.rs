//! The settings file: plain RON (players may edit it), one entry per section with its version, the section data
//! kept as raw RON text so sections this build does not know (or that a newer build wrote) survive a save
//! unchanged.
//!
//! ```ron
//! (
//!     version: 1,
//!     sections: {
//!         "accessibility": (version: 1, data: (reduced_motion: false)),
//!         "camera": (version: 1, data: (sensitivity_x: 0.003, ...)),
//!     },
//! )
//! ```
//!
//! [`load_file`] applies every known section through the registry and reports what it could not use;
//! [`compose_file`] writes the live values of every known section plus the preserved ones. Written with the
//! crash-safe writer of `sdk/save/storage/file.rs` (tmp + sync + rename, one backup).

use std::collections::BTreeMap;

use bevy::prelude::*;
use ron::value::RawValue;
use serde::{Deserialize, Serialize};

use super::registry::{SectionLoad, SettingsRegistry};

/// Settings file format version.
pub const SETTINGS_FILE_VERSION: u32 = 1;

/// One section as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSection {
    pub version: u32,
    pub data: Box<RawValue>,
}

/// The whole file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsFile {
    pub version: u32,
    pub sections: BTreeMap<String, StoredSection>,
}

/// Sections read from the file that are written back as they were (unknown to this build, or newer).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct PreservedSections(pub BTreeMap<String, StoredSection>);

/// What loading the file found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// Sections applied.
    pub applied: Vec<String>,
    /// Sections not applied, with the reason (their live defaults stay).
    pub rejected: Vec<(String, String)>,
    /// Sections kept for writing back unchanged (unknown key, or a newer version).
    pub preserved: Vec<String>,
}

/// Parses the file text (`Err`: the whole file is unusable, with the reason).
pub fn parse_file(text: &str) -> Result<SettingsFile, String> {
    let file: SettingsFile = ron::from_str(text).map_err(|error| error.to_string())?;
    if file.version != SETTINGS_FILE_VERSION {
        return Err(format!("settings file version {} (this build reads {SETTINGS_FILE_VERSION})", file.version));
    }
    Ok(file)
}

/// Applies every known section of `file` (see the module doc) and records the preserved ones.
pub fn load_file(world: &mut World, file: SettingsFile) -> LoadReport {
    let registry = world.get_resource::<SettingsRegistry>().cloned().unwrap_or_default();
    let mut report = LoadReport::default();
    let mut preserved = PreservedSections::default();
    for (key, stored) in file.sections {
        let Some(entry) = registry.entry(&key) else {
            report.preserved.push(key.clone());
            preserved.0.insert(key, stored);
            continue;
        };
        match (entry.load)(world, stored.version, stored.data.get_ron()) {
            SectionLoad::Applied => report.applied.push(key),
            SectionLoad::Newer => {
                report.preserved.push(key.clone());
                preserved.0.insert(key, stored);
            }
            SectionLoad::Rejected(reason) => report.rejected.push((key, reason)),
        }
    }
    world.insert_resource(preserved);
    report
}

/// The text of `file` exactly as [`compose_file`] writes it (the writer compares texts to decide whether the
/// live settings differ from the file).
pub fn file_text(file: &SettingsFile) -> Result<String, String> {
    ron::ser::to_string_pretty(file, ron::ser::PrettyConfig::default()).map_err(|error| error.to_string())
}

/// The live values of every registered section, as `key -> RON text` (sections not available yet are absent).
pub fn capture_sections(world: &World) -> BTreeMap<String, (u32, String)> {
    let Some(registry) = world.get_resource::<SettingsRegistry>() else {
        return BTreeMap::new();
    };
    registry
        .entries()
        .iter()
        .filter_map(|entry| (entry.capture)(world).map(|text| (entry.key.to_owned(), (entry.version, text))))
        .collect()
}

/// The file text for `live` sections plus `preserved` ones (a live section replaces a preserved one only when
/// the preserved one is not newer: a newer build's data is never downgraded).
pub fn compose_file(live: &BTreeMap<String, (u32, String)>, preserved: &PreservedSections) -> Result<String, String> {
    let mut sections = preserved.0.clone();
    for (key, (version, text)) in live {
        if sections.get(key).is_some_and(|kept| kept.version > *version) {
            continue;
        }
        let data = RawValue::from_boxed_ron(text.clone().into_boxed_str()).map_err(|error| error.to_string())?;
        sections.insert(key.clone(), StoredSection { version: *version, data });
    }
    let file = SettingsFile { version: SETTINGS_FILE_VERSION, sections };
    ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).map_err(|error| error.to_string())
}
