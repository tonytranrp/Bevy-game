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
//!
//! A known section the loader refuses (it does not parse or validate, e.g. a rebind that conflicts with a new
//! default binding) is never replaced by the defaults on disk: it is kept in [`RejectedSections`] and written back
//! verbatim ([`compose_keeping`]) until the player changes that section in game; from then on the live values
//! are written.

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

/// A refused section, kept for writing back (see the module doc).
#[derive(Debug, Clone, PartialEq)]
pub struct RejectedSection {
    /// The section as stored.
    pub stored: StoredSection,
    /// The live values (the defaults) right after the load; `None` while the section's resources do not exist.
    pub live_at_load: Option<String>,
}

impl RejectedSection {
    /// Whether the player left the section alone (`live`: its live text now, if available).
    fn untouched(&self, live: Option<&str>) -> bool {
        match (live, self.live_at_load.as_deref()) {
            (Some(live), Some(at_load)) => live == at_load,
            _ => true,
        }
    }
}

/// Refused sections written back verbatim until the player changes them (see the module doc).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct RejectedSections(pub BTreeMap<String, RejectedSection>);

impl RejectedSections {
    /// Follows the live sections: records the live text the first time it exists, and lets go of a section the
    /// player changed (its live values are written from then on).
    pub fn follow(&mut self, live: &BTreeMap<String, (u32, String)>) {
        self.0.retain(|key, section| {
            let Some((_, text)) = live.get(key) else { return true };
            if section.live_at_load.is_none() {
                section.live_at_load = Some(text.clone());
            }
            section.live_at_load.as_ref() == Some(text)
        });
    }
}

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
    let mut rejected = RejectedSections::default();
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
            SectionLoad::Rejected(reason) | SectionLoad::Salvaged(reason) => {
                rejected.0.insert(key.clone(), RejectedSection { stored, live_at_load: None });
                report.rejected.push((key, reason));
            }
        }
    }
    rejected.follow(&capture_sections(world));
    world.insert_resource(preserved);
    world.insert_resource(rejected);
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

/// [`compose_file`], with every refused section the player left alone written back as it was stored.
pub fn compose_keeping(
    live: &BTreeMap<String, (u32, String)>,
    preserved: &PreservedSections,
    rejected: &RejectedSections,
) -> Result<String, String> {
    let mut live = live.clone();
    let mut kept = preserved.clone();
    for (key, section) in &rejected.0 {
        if section.untouched(live.get(key).map(|(_, text)| text.as_str())) {
            live.remove(key);
            kept.0.insert(key.clone(), section.stored.clone());
        }
    }
    compose_file(&live, &kept)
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// A hand-edited file: comments, trailing commas, odd spacing all parse (RON), sections stay verbatim.
    #[test]
    fn hand_edited_files_parse() {
        let text = "// my settings\n(\n  version: 1, // the format\n  sections: {\n    \"camera\": (version: 1, data: (fov_deg: 70.0,),), /* wide */\n  },\n)\n";
        let file = parse_file(text).expect("parses");
        assert_eq!(file.sections.get("camera").map(|section| section.data.get_ron()), Some("(fov_deg: 70.0,)"));
        assert!(parse_file("(version: 2, sections: {})").is_err(), "a newer file format is refused");
    }

    proptest! {
        /// Arbitrary text never panics the parser.
        #[test]
        fn arbitrary_text_never_panics(text in r"\PC{0,300}") {
            let _ = parse_file(&text);
        }

        /// Whatever sections are composed, the file parses back to the same sections.
        #[test]
        fn composed_files_parse_back(values in prop::collection::btree_map("[a-z_]{1,12}", (0u32..5, -1e6f64..1e6), 0..6)) {
            let live: BTreeMap<String, (u32, String)> =
                values.iter().map(|(key, (version, value))| (key.clone(), (*version, format!("(value: {value:?})")))).collect();
            let text = compose_file(&live, &PreservedSections::default()).expect("composes");
            let file = parse_file(&text).expect("parses back");
            prop_assert_eq!(file.sections.len(), live.len());
            for (key, (version, data)) in &live {
                let section = file.sections.get(key).expect("section kept");
                prop_assert_eq!(section.version, *version);
                prop_assert_eq!(section.data.get_ron(), data.as_str());
            }
        }

        /// A refused section is written back verbatim while untouched, and replaced once the player changes it.
        #[test]
        fn refused_sections_ride_along_until_changed(stored in "[0-9]{1,6}", live in "[0-9]{1,6}") {
            let raw = RawValue::from_boxed_ron(format!("(old: {stored})").into_boxed_str()).expect("raw");
            let at_load = "(new: 0)".to_owned();
            let mut rejected = RejectedSections::default();
            rejected.0.insert(
                "input_bindings".to_owned(),
                RejectedSection { stored: StoredSection { version: 1, data: raw }, live_at_load: None },
            );
            let defaults = BTreeMap::from([("input_bindings".to_owned(), (1, at_load.clone()))]);
            rejected.follow(&defaults);
            let text = compose_keeping(&defaults, &PreservedSections::default(), &rejected).expect("compose");
            let kept = format!("(old: {stored})");
            prop_assert!(text.contains(&kept), "{}", text);
            let changed = BTreeMap::from([("input_bindings".to_owned(), (1, format!("(new: {live}1)")))]);
            rejected.follow(&changed);
            prop_assert!(rejected.0.is_empty(), "a change lets go");
            let text = compose_keeping(&changed, &PreservedSections::default(), &rejected).expect("compose");
            prop_assert!(!text.contains("old:"), "{}", text);
        }
    }
}
