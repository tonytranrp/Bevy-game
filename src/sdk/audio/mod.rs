//! Audio on `bevy_seedling` (Firewheel). Every seedling type stays in this folder; Bevy's own `audio` feature is off.
//!
//! - `backend.rs`: [`AudioOutput`]: seedling (cpal) only runs with an output device, never in unit tests or with
//!   `SENTINEL_AUDIO=off` (CI has no audio hardware).
//! - `mixer.rs`: buses `Master <- {Music, Ambience, Sfx, Ui, Vo}`, peak meter + limiter on `Master`, pools.
//! - `settings.rs`: [`AudioSettings`] (a fader per bus) and the `audio` settings section.
//! - `music.rs`: [`MusicDeck`] (one looped cue, real-time fades; `MusicCueRequested` is handled in `scene/audio`).
//! - `cues.rs`: [`SoundCuePlayer`] (one-shot cues, `SoundCueRequested`).
//! - `tuning.rs`: `assets/config/audio.ron` ([`AudioTuning`]).
//! - `dev.rs` (`--features dev`): the "dev audio: ..." log line.
//!
//! Planned (`Design/Audio/01_music_and_voice_plan.md`): stems + bar-line layer changes (`music.ron`), VO ducking,
//! ambience beds, the `audio_banks` loading stage (disabled in `loading_plan.ron`).

pub mod backend;
pub mod cues;
#[cfg(feature = "dev")]
mod dev;
pub mod mixer;
pub mod music;
pub mod settings;
pub mod tuning;

use bevy::prelude::*;

pub use backend::AudioOutput;
pub use cues::SoundCuePlayer;
pub use music::MusicDeck;
pub use settings::AudioSettings;
pub use tuning::AudioTuning;

use crate::sdk::settings::RegisterSettingsSection;

/// Audio output decision, tuning, settings section, music deck; seedling + mixer when an output exists.
pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        tuning::plugin(app);
        app.init_resource::<AudioSettings>()
            .init_resource::<MusicDeck>()
            .register_settings_section::<settings::AudioSection>();

        let output = backend::detect();
        match &output {
            AudioOutput::Active => {
                app.add_plugins(bevy_seedling::SeedlingPlugins);
                mixer::plugin(app);
                app.add_systems(PostUpdate, music::drive_deck);
                #[cfg(feature = "dev")]
                dev::plugin(app);
            }
            AudioOutput::Off(reason) => info!("audio off: {reason}"),
        }
        app.insert_resource(output);
    }
}
