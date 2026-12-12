//! The settings-section registry (contract C5): every persisted group of player settings is one
//! [`SettingsSection`] with a stable key, a version, a serde data type, validation with a fallback, an apply
//! step and per-field edits. Register it once:
//!
//! ```ignore
//! app.register_settings_section::<CameraSection>();                    // apply = the trait's `apply`
//! app.register_settings_section_with::<GraphicsSection>(apply_graphics); // apply from a higher layer
//! ```
//!
//! The file (`persist.rs`) and the `ChangeSettingRequested` order (`logic/settings`) then work for every section without
//! knowing its type: they go through the type-erased [`SectionEntry`] functions.

#[cfg(test)]
use std::collections::BTreeSet;
use std::fmt;

use bevy::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Why one field could not be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldError {
    /// The section has no such field.
    UnknownField,
    /// The text is not a value of the field's type (the parser's message).
    BadValue(String),
    /// The value parses but is outside the allowed range.
    OutOfRange,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownField => f.write_str("there is no such setting"),
            Self::BadValue(reason) => write!(f, "the value is not valid ({reason})"),
            Self::OutOfRange => f.write_str("the value is out of range"),
        }
    }
}

/// Parses one field value from RON text (`true`, `1.5`, `Left`, `Some(Taa)`, ...).
pub fn parse_field<T: DeserializeOwned>(text: &str) -> Result<T, FieldError> {
    ron::from_str(text).map_err(|error| FieldError::BadValue(error.code.to_string()))
}

/// Generates a section's `set_field`: one match arm per listed field, each parsed with [`parse_field`].
#[macro_export]
macro_rules! settings_fields {
    ($data:expr, $field:expr, $value:expr, [$($name:ident),+ $(,)?]) => {
        match $field {
            $(stringify!($name) => {
                $data.$name = $crate::sdk::settings::registry::parse_field($value)?;
                Ok(())
            })+
            _ => Err($crate::sdk::settings::registry::FieldError::UnknownField),
        }
    };
}

/// One persisted group of settings (see the module doc).
pub trait SettingsSection: 'static {
    /// Stable key in the file and in `ChangeSettingRequested` (`<key>.<field>`). Never rename one that shipped.
    const KEY: &'static str;
    /// Version of [`Self::Data`]'s shape.
    const VERSION: u32;
    /// The stored form (plain data; enums by variant name).
    type Data: Serialize + DeserializeOwned + Clone + PartialEq + Send + Sync + 'static;

    /// The live values (`None` while the live resources do not exist yet).
    fn capture(world: &World) -> Option<Self::Data>;

    /// Checks loaded or edited data: `Ok` with the value to use (possibly clamped into range), or `Err` with the
    /// reason to fall back to the live defaults.
    fn validate(data: Self::Data, world: &World) -> Result<Self::Data, String>;

    /// Puts validated data into the live resources.
    fn apply(world: &mut World, data: Self::Data);

    /// Sets one field from RON text (use [`settings_fields!`]).
    fn set_field(data: &mut Self::Data, field: &str, value: &str) -> Result<(), FieldError>;

    /// After `validate` refused loaded data: the part that can still be used, with a short note of what was
    /// left out (none by default: the whole section falls back to the defaults). The stored section is written
    /// back unchanged either way until the player changes it.
    fn salvage(data: Self::Data, world: &World) -> Option<(Self::Data, String)> {
        let _ = (data, world);
        None
    }

    /// The values a choice field (an enum, an option of one) can take, as RON text in cycle order, for a
    /// settings screen (`fields.rs`); empty for every other field (the default).
    fn choices(field: &str) -> &'static [&'static str] {
        let _ = field;
        &[]
    }

    /// Upgrades the RON text of an older `version` to the current one (none by default).
    fn migrate(version: u32, text: &str) -> Result<String, String> {
        let _ = text;
        Err(format!("no upgrade from version {version}"))
    }
}

/// What a section entry reports back when loading its stored text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionLoad {
    /// Applied.
    Applied,
    /// Stored by a newer build: not applied, kept as it is in the file.
    Newer,
    /// Unusable (parse, migration or validation error): not applied, the live defaults stay.
    Rejected(String),
    /// Refused as a whole, but a valid part was applied (`SettingsSection::salvage`); the reason says what.
    Salvaged(String),
}

/// A section, type-erased (see [`SettingsSection`]).
#[derive(Clone, Copy)]
pub struct SectionEntry {
    pub key: &'static str,
    pub version: u32,
    /// The live values as RON text (`None`: not available yet).
    pub capture: fn(&World) -> Option<String>,
    /// Applies stored RON text of `version`.
    pub load: fn(&mut World, u32, &str) -> SectionLoad,
    /// Sets `field` to the RON text `value` (validated; out-of-range values are refused, not clamped).
    pub set: fn(&mut World, &str, &str) -> Result<(), FieldError>,
    /// The values of a choice field (see [`SettingsSection::choices`]).
    pub choices: fn(&str) -> &'static [&'static str],
}

/// Every registered section, in registration order.
#[derive(Resource, Default, Clone)]
pub struct SettingsRegistry {
    entries: Vec<SectionEntry>,
}

impl SettingsRegistry {
    /// The sections.
    pub fn entries(&self) -> &[SectionEntry] {
        &self.entries
    }

    /// The section with `key`.
    pub fn entry(&self, key: &str) -> Option<&SectionEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    /// The registered keys.
    #[cfg(test)]
    pub fn keys(&self) -> BTreeSet<&'static str> {
        self.entries.iter().map(|entry| entry.key).collect()
    }

    /// Adds `entry`; a second section with the same key is refused (logged).
    pub fn add(&mut self, entry: SectionEntry) {
        if self.entry(entry.key).is_some() {
            error!("settings section {:?} is registered twice; the second one is ignored", entry.key);
            return;
        }
        self.entries.push(entry);
    }
}

fn capture_text<S: SettingsSection>(world: &World) -> Option<String> {
    S::capture(world).and_then(|data| ron::to_string(&data).ok())
}

fn decode<S: SettingsSection>(version: u32, text: &str) -> Result<S::Data, String> {
    let current = if version < S::VERSION {
        let mut upgraded = text.to_owned();
        for from in version..S::VERSION {
            upgraded = S::migrate(from, &upgraded)?;
        }
        upgraded
    } else {
        text.to_owned()
    };
    ron::from_str(&current).map_err(|error| error.to_string())
}

/// Loads with the section's own apply, or with `apply`.
fn load_with<S: SettingsSection>(
    world: &mut World,
    version: u32,
    text: &str,
    apply: fn(&mut World, S::Data),
) -> SectionLoad {
    if version > S::VERSION {
        return SectionLoad::Newer;
    }
    let data = match decode::<S>(version, text) {
        Ok(data) => data,
        Err(reason) => return SectionLoad::Rejected(reason),
    };
    let reason = match S::validate(data.clone(), world) {
        Ok(valid) => {
            apply(world, valid);
            return SectionLoad::Applied;
        }
        Err(reason) => reason,
    };
    let part = S::salvage(data, world)
        .and_then(|(part, left_out)| S::validate(part, world).ok().map(|valid| (valid, left_out)));
    match part {
        Some((valid, left_out)) => {
            apply(world, valid);
            SectionLoad::Salvaged(format!("{reason}; the rest is used, left out: {left_out}"))
        }
        None => SectionLoad::Rejected(reason),
    }
}

fn set_with<S: SettingsSection>(
    world: &mut World,
    field: &str,
    value: &str,
    apply: fn(&mut World, S::Data),
) -> Result<(), FieldError> {
    let Some(mut data) = S::capture(world) else {
        return Err(FieldError::UnknownField);
    };
    S::set_field(&mut data, field, value)?;
    match S::validate(data.clone(), world) {
        Ok(checked) if checked == data => {
            apply(world, checked);
            Ok(())
        }
        Ok(_) | Err(_) => Err(FieldError::OutOfRange),
    }
}

/// Monomorphised entry of `S` (its own `apply`).
fn entry<S: SettingsSection>() -> SectionEntry {
    SectionEntry {
        key: S::KEY,
        version: S::VERSION,
        capture: capture_text::<S>,
        load: |world, version, text| load_with::<S>(world, version, text, S::apply),
        set: |world, field, value| set_with::<S>(world, field, value, S::apply),
        choices: S::choices,
    }
}

/// Registration on the `App` (see the module doc).
pub trait RegisterSettingsSection {
    /// Registers `S` with its own `apply`.
    fn register_settings_section<S: SettingsSection>(&mut self) -> &mut Self;

    /// Registers `S`, applying through `apply` (for sections whose apply step needs a higher layer, e.g. an
    /// order message).
    fn register_settings_section_with<S: SettingsSection>(&mut self, apply: fn(&mut World, S::Data)) -> &mut Self;
}

impl RegisterSettingsSection for App {
    fn register_settings_section<S: SettingsSection>(&mut self) -> &mut Self {
        self.init_resource::<SettingsRegistry>();
        self.world_mut().resource_mut::<SettingsRegistry>().add(entry::<S>());
        self
    }

    fn register_settings_section_with<S: SettingsSection>(&mut self, apply: fn(&mut World, S::Data)) -> &mut Self {
        self.init_resource::<SettingsRegistry>();
        if self.world().resource::<SettingsRegistry>().entry(S::KEY).is_some() {
            error!("settings section {:?} is registered twice; the second one is ignored", S::KEY);
            return self;
        }
        // A plain `fn` pointer cannot capture `apply`: it travels through a resource keyed by the section.
        self.world_mut().resource_mut::<SettingsRegistry>().add(SectionEntry {
            key: S::KEY,
            version: S::VERSION,
            capture: capture_text::<S>,
            load: |world, version, text| match world.get_resource::<CustomApply<S>>().map(|custom| custom.0) {
                Some(apply) => load_with::<S>(world, version, text, apply),
                None => load_with::<S>(world, version, text, S::apply),
            },
            set: |world, field, value| match world.get_resource::<CustomApply<S>>().map(|custom| custom.0) {
                Some(apply) => set_with::<S>(world, field, value, apply),
                None => set_with::<S>(world, field, value, S::apply),
            },
            choices: S::choices,
        });
        self.insert_resource(CustomApply::<S>(apply));
        self
    }
}

/// The apply function of a section registered with [`RegisterSettingsSection::register_settings_section_with`].
#[derive(Resource)]
struct CustomApply<S: SettingsSection>(fn(&mut World, S::Data));
