//! One-shot sound cues on the interface bus: [`SoundCuePlayer::play`]. A cue plays the file `audio.ron`
//! `sound_cues` lists for it; unlisted cues (all of them today: nothing is recorded yet), a missing file or no
//! audio output stay silent (debug log; a listed file that is missing is logged once at info).

use std::collections::HashSet;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_seedling::prelude::*;

use super::backend::AudioOutput;
use super::mixer::UiPool;
use super::music::asset_file_exists;
use super::tuning::AudioTuning;
use crate::sdk::assets::frontend::SoundCue;

/// Plays one-shot cues (see the module doc).
#[derive(SystemParam)]
pub struct SoundCuePlayer<'w, 's> {
    commands: Commands<'w, 's>,
    asset_server: Res<'w, AssetServer>,
    tuning: Res<'w, AudioTuning>,
    output: Res<'w, AudioOutput>,
    reported: Local<'s, HashSet<String>>,
}

impl SoundCuePlayer<'_, '_> {
    /// Plays `cue` once (or logs why not).
    pub fn play(&mut self, cue: SoundCue) {
        let Some(path) = self.tuning.sound_cues.get(&cue) else {
            debug!("sound cue {cue:?}: no file listed in audio.ron");
            return;
        };
        if !self.output.is_active() {
            debug!("sound cue {cue:?}: no audio output");
            return;
        }
        if !asset_file_exists(path) {
            if self.reported.insert(path.clone()) {
                info!("sound cue {cue:?}: {path} does not exist; it stays silent");
            }
            return;
        }
        self.commands.spawn((UiPool, SamplePlayer::new(self.asset_server.load(path.clone()))));
    }
}
