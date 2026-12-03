//! The embedded-data pattern shared by every world data file (like `sdk/assets/frontend`):
//! the RON text is compiled into the binary, parsed and validated while the app is built,
//! and inserted as a resource. An invalid file never panics: it logs every error, inserts
//! [`DataError<T>`] and, when the type has one, its safe fallback.

use std::marker::PhantomData;

use bevy::prelude::*;
use serde::de::DeserializeOwned;

use super::validate::{DataErrors, WorldDataError};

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
        let data: Self = ron::from_str(text).map_err(|error| DataErrors(vec![WorldDataError::Parse(error.to_string())]))?;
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
    match T::embedded() {
        Ok(data) => {
            app.insert_resource(data);
        }
        Err(errors) => {
            error!("{} is invalid, using the fallback: {errors}", T::NAME);
            app.insert_resource(DataError::<T>::new(errors));
            if let Some(fallback) = T::fallback() {
                app.insert_resource(fallback);
            }
        }
    }
}
