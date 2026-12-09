//! Front-end hand-off tuning, from assets/config/frontend.ron, embedded at compile time.
//!
//! Parsed and validated while the app is built by the shared loader (`sdk::assets::embedded`). A
//! valid file is inserted as [`FrontEndTuning`]; an invalid one logs an error, inserts
//! [`FrontEndTuningError`] and the safe [`FrontEndTuning::fallback`] (instant hand-off), never a
//! panic.
//!
//! - `schema.rs`: the types (and the ids shared with the event types).
//! - `validate.rs`: the rules, the fallback and their tests.

pub mod schema;
pub mod validate;

use bevy::prelude::*;

use super::embedded::{EmbeddedConfig, install_config};

pub use schema::{Channel, FrontEndCue, FrontEndTuning, Group, HeroId, Pose, SoundCue, Timeline, UiHero};
pub use validate::FrontEndError;

const TUNING_RON: &str = include_str!("../../../../assets/config/frontend.ron");

/// The text compiled into the binary (test fixture; the app installs it through the shared loader).
#[cfg(test)]
pub(crate) fn embedded_text() -> &'static str {
    TUNING_RON
}

/// Present (next to the fallback tuning) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct FrontEndTuningError(
    #[expect(dead_code, reason = "read by the planned debug overlay and the inspector")] pub FrontEndError,
);

impl EmbeddedConfig for FrontEndTuning {
    const CONFIG_NAME: &'static str = "frontend tuning";
    type Error = FrontEndError;
    type ErrorResource = FrontEndTuningError;

    fn config_text() -> &'static str {
        TUNING_RON
    }

    fn parse_config(text: &str) -> Result<Self, FrontEndError> {
        Self::parse(text)
    }

    /// The instant hand-off.
    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: FrontEndError) -> FrontEndTuningError {
        FrontEndTuningError(error)
    }
}

/// Inserts [`FrontEndTuning`] (valid file or fallback) and, on error, [`FrontEndTuningError`].
pub fn plugin(app: &mut App) {
    install_config::<FrontEndTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn shared_loader_installs_the_file_or_error_and_fallback() {
        assert_embedded_is_valid::<FrontEndTuning>();
        let message = assert_broken_text_installs_error_and_fallback::<FrontEndTuning>();
        assert!(message.starts_with("cannot parse"), "{message}");
        let mut app = App::new();
        crate::sdk::assets::embedded::install_config_from_text::<FrontEndTuning>(&mut app, "(");
        assert_eq!(
            app.world().get_resource::<FrontEndTuning>(),
            Some(&FrontEndTuning::fallback()),
            "the instant fallback"
        );
    }
}
