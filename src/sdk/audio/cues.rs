//! Sound cues facade, STUB (planned on `bevy_seedling`, not a dependency yet).
//!
//! The game calls [`play_cue`]; today it only logs. To make it real: add `bevy_seedling` to
//! `Cargo.toml` (check its Bevy 0.20 support), add `bevy_seedling::SeedlingPlugin` in an
//! `AudioPlugin` here (Bevy's own audio is off), load the cue
//! samples in the planned `audio_banks` loading stage and spawn a `SamplePlayer` per cue.
//! Keep every seedling type inside `sdk/audio`.

use bevy::prelude::*;

/// STUB: plays a short one-shot sound identified by `cue` (a `Debug` name). Logs only.
pub fn play_cue(cue: impl std::fmt::Debug) {
    debug!("STUB sound cue {cue:?}");
}
