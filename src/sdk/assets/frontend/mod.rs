//! Front-end hand-off tuning, from assets/config/frontend.ron, embedded at compile time.
//!
//! Parsed and validated while the app is built (like the loading plan). A valid file is inserted
//! as [`FrontEndTuning`]; an invalid one logs an error, inserts [`FrontEndTuningError`] and the
//! safe [`FrontEndTuning::fallback`] (instant hand-off), never a panic.
//!
//! - `schema.rs`: the types (and the ids shared with the event types).
//! - `validate.rs`: the rules, the fallback and their tests.

pub mod schema;
pub mod validate;

use bevy::prelude::*;

pub use schema::{Channel, FrontEndCue, FrontEndTuning, Group, HeroId, Pose, SoundCue, Timeline, UiHero};
pub use validate::FrontEndError;

const TUNING_RON: &str = include_str!("../../../../assets/config/frontend.ron");

/// Present (next to the fallback tuning) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct FrontEndTuningError(#[expect(dead_code, reason = "read by the planned debug overlay and the inspector")] pub FrontEndError);

/// The text compiled into the binary.
pub(crate) fn embedded_text() -> &'static str {
    TUNING_RON
}

/// Inserts [`FrontEndTuning`] (valid file or fallback) and, on error, [`FrontEndTuningError`].
pub fn plugin(app: &mut App) {
    match FrontEndTuning::parse(embedded_text()) {
        Ok(tuning) => {
            app.insert_resource(tuning);
        }
        Err(error) => {
            error!("frontend tuning is invalid, using the instant fallback: {error}");
            app.insert_resource(FrontEndTuningError(error));
            app.insert_resource(FrontEndTuning::fallback());
        }
    }
}
