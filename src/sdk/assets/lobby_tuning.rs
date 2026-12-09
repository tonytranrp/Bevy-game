//! Lobby tuning from `assets/config/lobby.ron` ([`LobbyTuning`]), read by the lobby rules
//! (`logic/lobby`). Embedded at compile time and validated by the shared loader
//! ([`super::embedded`]); an invalid file inserts [`LobbyTuningError`] and [`LobbyTuning::fallback`].

use bevy::prelude::*;
use serde::Deserialize;

use super::embedded::{EmbeddedConfig, install_config, parse_ron};

const LOBBY_RON: &str = include_str!("../../../assets/config/lobby.ron");

/// Schema version this build reads.
const VERSION: u32 = 1;
/// Longest allowed countdown (seconds).
const MAX_COUNTDOWN_SECONDS: u32 = 30;

/// Lobby numbers.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct LobbyTuning {
    /// Schema version (1).
    pub version: u32,
    /// Whole seconds from "everyone ready" to `PlayRequested` (1..=30).
    pub countdown_seconds: u32,
}

/// Why the lobby tuning was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LobbyTuningErrorKind {
    /// The RON text does not match the schema.
    #[error("cannot parse lobby tuning: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported lobby tuning version {0}")]
    Version(u32),
    /// A number is out of its range.
    #[error("invalid value in lobby tuning: {0}")]
    BadValue(String),
}

/// Present (next to the fallback) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct LobbyTuningError(
    #[expect(dead_code, reason = "read by the planned debug overlay; the loader logs it")] pub LobbyTuningErrorKind,
);

impl LobbyTuning {
    /// Every rule. Pure.
    pub fn validate(self) -> Result<(), LobbyTuningErrorKind> {
        if self.version != VERSION {
            return Err(LobbyTuningErrorKind::Version(self.version));
        }
        if !(1..=MAX_COUNTDOWN_SECONDS).contains(&self.countdown_seconds) {
            return Err(LobbyTuningErrorKind::BadValue(format!(
                "countdown_seconds must be 1..={MAX_COUNTDOWN_SECONDS}"
            )));
        }
        Ok(())
    }

    /// Safe tuning used when the file is invalid (a 3 s countdown). Passes [`Self::validate`].
    pub fn fallback() -> Self {
        Self { version: VERSION, countdown_seconds: 3 }
    }
}

impl EmbeddedConfig for LobbyTuning {
    const CONFIG_NAME: &'static str = "lobby tuning";
    type Error = LobbyTuningErrorKind;
    type ErrorResource = LobbyTuningError;

    fn config_text() -> &'static str {
        LOBBY_RON
    }

    fn parse_config(text: &str) -> Result<Self, LobbyTuningErrorKind> {
        let tuning: Self = parse_ron(text).map_err(LobbyTuningErrorKind::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: LobbyTuningErrorKind) -> LobbyTuningError {
        LobbyTuningError(error)
    }
}

/// Inserts [`LobbyTuning`] (valid file or fallback) and, on error, [`LobbyTuningError`].
pub fn plugin(app: &mut App) {
    install_config::<LobbyTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn embedded_file_and_fallback_are_valid() {
        assert_eq!(assert_embedded_is_valid::<LobbyTuning>(), LobbyTuning::fallback());
        assert_eq!(LobbyTuning::fallback().validate(), Ok(()));
    }

    #[test]
    fn broken_text_gives_error_and_fallback() {
        let message = assert_broken_text_installs_error_and_fallback::<LobbyTuning>();
        assert!(message.starts_with("cannot parse lobby tuning"), "{message}");
    }

    #[test]
    fn out_of_range_values_are_rejected_with_a_reason() {
        for seconds in [0, 31, u32::MAX] {
            let tuning = LobbyTuning { version: 1, countdown_seconds: seconds };
            assert!(
                matches!(tuning.validate(), Err(LobbyTuningErrorKind::BadValue(what)) if what.contains("countdown_seconds"))
            );
        }
        assert_eq!(LobbyTuning { version: 2, countdown_seconds: 3 }.validate(), Err(LobbyTuningErrorKind::Version(2)));
    }
}
