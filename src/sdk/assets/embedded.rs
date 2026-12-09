//! The one embedded-config loader. Every tuning / data file under `assets/config/` is compiled
//! into the binary (`include_str!`), parsed and validated while the app is built, and inserted as
//! a resource. An invalid file never panics: the loader logs the error, inserts an error resource
//! and, when the type has one, its safe fallback.
//!
//! Two ways in:
//! - [`EmbeddedConfig`]: any config with its own error type and error resource (sky, terrain,
//!   front end, loading plan). Install with [`install_config`].
//! - [`EmbeddedData`]: the world-data flavour (a `version` field, a list of `WorldDataError`s,
//!   [`DataError<T>`] as the error resource). Every `EmbeddedData` is an `EmbeddedConfig`;
//!   install with [`install`]. `sdk/world/embedded.rs` re-exports this module (shim until the
//!   infra final pass).
//!
//! [`parse_ron`] is the shared first step (text -> typed value, error as text).

use std::fmt::Display;
use std::marker::PhantomData;

use bevy::prelude::*;
use serde::de::DeserializeOwned;

use crate::sdk::world::validate::{DataErrors, WorldDataError};

/// Parses RON text into `T`; the error is the parser's message (with line and column).
pub fn parse_ron<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

/// A config file embedded at compile time, with its own error type and error resource.
pub trait EmbeddedConfig: Resource + Sized {
    /// Name used in logs, e.g. "sky tuning".
    const CONFIG_NAME: &'static str;
    /// Why the text was rejected (parse error or a broken rule).
    type Error: Display;
    /// Inserted when the embedded text is invalid.
    type ErrorResource: Resource;

    /// The text compiled into the binary.
    fn config_text() -> &'static str;

    /// Parses and validates `text`. Pure.
    fn parse_config(text: &str) -> Result<Self, Self::Error>;

    /// What to use when the text is invalid. `None` = insert nothing (consumers treat the
    /// resource as optional and refuse or block what needs it).
    fn config_fallback() -> Option<Self>;

    /// Wraps the error for the world.
    fn error_resource(error: Self::Error) -> Self::ErrorResource;
}

/// Inserts `T` from its embedded text (valid), or `T::ErrorResource` plus `T::config_fallback()`.
pub fn install_config<T: EmbeddedConfig>(app: &mut App) {
    install_config_from_text::<T>(app, T::config_text());
}

/// [`install_config`] with explicit text (tests feed broken text through here).
pub fn install_config_from_text<T: EmbeddedConfig>(app: &mut App, text: &str) {
    install_parsed(app, T::parse_config(text));
}

/// Inserts a parse result: the config, or its error resource plus the fallback (if any).
fn install_parsed<T: EmbeddedConfig>(app: &mut App, parsed: Result<T, T::Error>) {
    match parsed {
        Ok(config) => {
            app.insert_resource(config);
        }
        Err(error) => {
            let fallback = T::config_fallback();
            if fallback.is_some() {
                error!("{} is invalid, using the fallback: {error}", T::CONFIG_NAME);
            } else {
                error!("{} is invalid (no fallback): {error}", T::CONFIG_NAME);
            }
            app.insert_resource(T::error_resource(error));
            if let Some(fallback) = fallback {
                app.insert_resource(fallback);
            }
        }
    }
}

/// A world data file embedded at compile time.
pub trait EmbeddedData: Resource + DeserializeOwned + Sized {
    /// Name used in logs and errors, e.g. "region catalog".
    const NAME: &'static str;
    /// Schema version this build reads.
    const VERSION: u32;

    /// The text compiled into the binary.
    fn embedded_text() -> &'static str;

    /// The file's own `version` field.
    fn version(&self) -> u32;

    /// Every rule violation (empty = valid). Pure.
    fn validate(&self) -> Vec<WorldDataError>;

    /// What to use when the file is invalid. `None` = insert nothing (consumers treat the
    /// resource as optional and refuse what needs it).
    fn fallback() -> Option<Self>;

    /// Parses and validates `text`.
    fn parse(text: &str) -> Result<Self, DataErrors> {
        let data: Self = parse_ron(text).map_err(|error| DataErrors(vec![WorldDataError::Parse(error)]))?;
        if data.version() != Self::VERSION {
            return Err(DataErrors(vec![WorldDataError::Version {
                file: Self::NAME,
                found: data.version(),
                expected: Self::VERSION,
            }]));
        }
        let errors = data.validate();
        if errors.is_empty() { Ok(data) } else { Err(DataErrors(errors)) }
    }

    /// Parses and validates the embedded text.
    fn embedded() -> Result<Self, DataErrors> {
        Self::parse(Self::embedded_text())
    }
}

impl<T: EmbeddedData> EmbeddedConfig for T {
    const CONFIG_NAME: &'static str = T::NAME;
    type Error = DataErrors;
    type ErrorResource = DataError<T>;

    fn config_text() -> &'static str {
        T::embedded_text()
    }

    fn parse_config(text: &str) -> Result<Self, DataErrors> {
        T::parse(text)
    }

    fn config_fallback() -> Option<Self> {
        T::fallback()
    }

    fn error_resource(errors: DataErrors) -> DataError<T> {
        DataError::new(errors)
    }
}

/// Present when the embedded file of `T` is invalid (next to `T`'s fallback, if it has one).
#[derive(Resource, Debug, Clone)]
pub struct DataError<T> {
    /// Every error found.
    pub errors: DataErrors,
    _data: PhantomData<fn() -> T>,
}

impl<T> DataError<T> {
    /// Wraps the errors of `T`'s file.
    pub fn new(errors: DataErrors) -> Self {
        Self { errors, _data: PhantomData }
    }
}

/// Inserts `T` (valid file), or [`DataError<T>`] plus `T::fallback()`.
pub fn install<T: EmbeddedData>(app: &mut App) {
    install_parsed(app, T::embedded());
}

/// Shared checks for the config tests (each config proves its own file and fallback with these).
#[cfg(test)]
pub mod testing {
    use super::{EmbeddedConfig, install_config_from_text};
    use bevy::prelude::*;

    /// The embedded text parses and validates.
    pub fn assert_embedded_is_valid<T: EmbeddedConfig>() -> T {
        match T::parse_config(T::config_text()) {
            Ok(config) => config,
            Err(error) => panic!("embedded {} is invalid: {error}", T::CONFIG_NAME),
        }
    }

    /// Broken RON text installs the error resource and, when `T` has one, the fallback; valid
    /// text installs only `T`. Returns the error message for further checks.
    pub fn assert_broken_text_installs_error_and_fallback<T: EmbeddedConfig>() -> String {
        let broken = "(this is not valid RON";
        let message = match T::parse_config(broken) {
            Ok(_) => panic!("{} accepted broken text", T::CONFIG_NAME),
            Err(error) => error.to_string(),
        };
        let mut app = App::new();
        install_config_from_text::<T>(&mut app, broken);
        assert!(app.world().contains_resource::<T::ErrorResource>(), "{}: error resource", T::CONFIG_NAME);
        assert_eq!(
            app.world().contains_resource::<T>(),
            T::config_fallback().is_some(),
            "{}: the fallback is installed exactly when there is one",
            T::CONFIG_NAME
        );

        let mut app = App::new();
        install_config_from_text::<T>(&mut app, T::config_text());
        assert!(app.world().contains_resource::<T>(), "{}: valid text installs the config", T::CONFIG_NAME);
        assert!(!app.world().contains_resource::<T::ErrorResource>(), "{}: no error resource", T::CONFIG_NAME);
        message
    }
}
