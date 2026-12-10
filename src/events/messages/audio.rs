//! Audio orders. `MusicCueRequested` is handled by `scene/audio` (the music deck in `sdk/audio`); the lobby music
//! rules in `logic/audio` send it. One-shot front-end cues are `frontend::SoundCueRequested`.

use bevy::prelude::*;

/// Order: play the music `cue` (an `audio.ron` `music` key) at fader `level` (0..=1) reached over `fade_secs`
/// real seconds, or (`cue: None`) fade out over `fade_secs` and stop. Handled by `scene::audio`.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct MusicCueRequested {
    pub cue: Option<String>,
    pub level: f32,
    pub fade_secs: f32,
}
