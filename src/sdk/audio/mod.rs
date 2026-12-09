//! Audio wrapper, PLANNED on `bevy_seedling` (not a dependency yet: add it to `Cargo.toml` when audio is
//! built; Bevy's own `audio` feature stays off). Today: cues.rs (one-shot cues, log-only STUB);
//! later mixer.rs, channels.rs.
//!
//! Planned loading stage `audio_banks` (disabled in `assets/config/loading_plan.ron`):
//! add an `AudioBanks` asset collection in `sdk/assets/handles/`, a
//! `CollectionKey::AudioBanks` variant, and switch the stage to
//! `Collections([AudioBanks])`. Music then starts on the main menu without a hitch.

pub mod cues;

pub use cues::play_cue;
