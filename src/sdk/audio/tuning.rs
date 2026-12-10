//! Audio tuning from `assets/config/audio.ron` ([`AudioTuning`]): the master limiter, the music cues (files tried
//! in order, trim), the lobby music rules (levels and fades, read by `logic/audio`) and the one-shot sound cues.
//! Embedded at compile time and validated by the shared loader; an invalid file inserts [`AudioTuningError`] and
//! [`AudioTuning::fallback`]. Player volumes are the `audio` settings section (`settings.rs`), not this file.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;
use serde::Deserialize;

use crate::sdk::assets::embedded::{EmbeddedConfig, install_config, parse_ron};
use crate::sdk::assets::frontend::SoundCue;

const AUDIO_RON: &str = include_str!("../../../assets/config/audio.ron");

/// Schema version this build reads.
const VERSION: u32 = 1;
/// Longest fade (seconds).
const MAX_FADE_SECS: f32 = 30.0;

/// The look-ahead limiter on the master bus.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LimiterTuning {
    /// Output ceiling in `dBFS` (-6..=0).
    pub ceiling_db: f32,
    /// Seconds to react to a rising level (0 < x <= 1).
    pub attack_secs: f32,
    /// Seconds to let go (0 < x <= 1).
    pub release_secs: f32,
}

/// One music cue.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MusicCueDef {
    /// Asset paths tried in order; the first that exists plays (looped whole).
    pub files: Vec<String>,
    /// Trim in dB (-40..=6).
    pub volume_db: f32,
}

/// The lobby music rules (`logic/audio`). Levels are fader positions 0..=1, fades real seconds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LobbyMusicTuning {
    /// The cue (a key of [`AudioTuning::music`]).
    pub cue: String,
    /// Boot loading screen and title moment.
    pub intro_level: f32,
    /// The hand-off cinematic and the lobby.
    pub full_level: f32,
    /// From silence at the boot screen.
    pub boot_fade_in_secs: f32,
    /// Intro -> full.
    pub ready_fade_secs: f32,
    /// From silence when "Main menu" returns from a game.
    pub return_fade_in_secs: f32,
    /// `MatchStarting` or leaving the main menu.
    pub fade_out_secs: f32,
}

/// Audio numbers and file lists (see the module doc).
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct AudioTuning {
    /// Schema version (1).
    pub version: u32,
    pub limiter: LimiterTuning,
    /// Cue id -> files and trim.
    pub music: BTreeMap<String, MusicCueDef>,
    pub lobby: LobbyMusicTuning,
    /// One-shot cue -> file (unlisted cues are silent).
    pub sound_cues: HashMap<SoundCue, String>,
    /// Dev builds: seconds between two "dev audio" log lines.
    pub dev_log_secs: f32,
}

/// Why the audio tuning was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AudioTuningErrorKind {
    /// The RON text does not match the schema.
    #[error("cannot parse audio tuning: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported audio tuning version {0}")]
    Version(u32),
    /// A value is out of its range or a reference is unknown.
    #[error("invalid value in audio tuning: {0}")]
    BadValue(String),
}

/// Present (next to the fallback) when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct AudioTuningError(
    #[expect(dead_code, reason = "read by the planned debug overlay; the loader logs it")] pub AudioTuningErrorKind,
);

fn in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

/// An asset path the game may load: relative, inside `assets/`, not empty.
fn path_ok(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.contains('\\') && !path.contains(':') && !path.contains("..")
}

impl AudioTuning {
    /// Every rule. Pure.
    pub fn validate(&self) -> Result<(), AudioTuningErrorKind> {
        let bad = |what: &str| Err(AudioTuningErrorKind::BadValue(what.to_owned()));
        if self.version != VERSION {
            return Err(AudioTuningErrorKind::Version(self.version));
        }
        let limiter = self.limiter;
        if !in_range(limiter.ceiling_db, -6.0, 0.0) {
            return bad("limiter.ceiling_db must be -6..=0");
        }
        // NaN fails both comparisons.
        let time_ok = |secs: f32| secs > 0.0 && secs <= 1.0;
        if !time_ok(limiter.attack_secs) || !time_ok(limiter.release_secs) {
            return bad("limiter attack_secs and release_secs must be > 0 and <= 1");
        }
        for (id, cue) in &self.music {
            if id.is_empty() || cue.files.is_empty() || !cue.files.iter().all(|file| path_ok(file)) {
                return bad(&format!("music cue {id:?} needs an id and relative asset paths"));
            }
            if !in_range(cue.volume_db, -40.0, 6.0) {
                return bad(&format!("music cue {id:?} volume_db must be -40..=6"));
            }
        }
        let lobby = &self.lobby;
        if !self.music.contains_key(&lobby.cue) {
            return bad(&format!("lobby.cue {:?} is not a music cue", lobby.cue));
        }
        if !in_range(lobby.intro_level, 0.0, 1.0) || !in_range(lobby.full_level, 0.0, 1.0) {
            return bad("lobby levels must be 0..=1");
        }
        let fades = [lobby.boot_fade_in_secs, lobby.ready_fade_secs, lobby.return_fade_in_secs, lobby.fade_out_secs];
        if !fades.iter().all(|&secs| in_range(secs, 0.0, MAX_FADE_SECS)) {
            return bad(&format!("lobby fades must be 0..={MAX_FADE_SECS} s"));
        }
        if !self.sound_cues.values().all(|file| path_ok(file)) {
            return bad("sound_cues need relative asset paths");
        }
        if !in_range(self.dev_log_secs, 0.1, 60.0) {
            return bad("dev_log_secs must be 0.1..=60");
        }
        Ok(())
    }

    /// The shipped values (also used when the file is invalid). Passes [`Self::validate`].
    pub fn fallback() -> Self {
        let lobby_files = ["flac", "wav", "ogg"].map(|ext| format!("Audio/Music/_local/lobby.{ext}"));
        Self {
            version: VERSION,
            limiter: LimiterTuning { ceiling_db: -1.5, attack_secs: 0.005, release_secs: 0.15 },
            music: BTreeMap::from([("lobby".to_owned(), MusicCueDef { files: lobby_files.to_vec(), volume_db: 0.0 })]),
            lobby: LobbyMusicTuning {
                cue: "lobby".to_owned(),
                intro_level: 0.85,
                full_level: 1.0,
                boot_fade_in_secs: 4.0,
                ready_fade_secs: 3.0,
                return_fade_in_secs: 2.0,
                fade_out_secs: 2.0,
            },
            sound_cues: HashMap::new(),
            dev_log_secs: 1.0,
        }
    }
}

impl EmbeddedConfig for AudioTuning {
    const CONFIG_NAME: &'static str = "audio tuning";
    type Error = AudioTuningErrorKind;
    type ErrorResource = AudioTuningError;

    fn config_text() -> &'static str {
        AUDIO_RON
    }

    fn parse_config(text: &str) -> Result<Self, AudioTuningErrorKind> {
        let tuning: Self = parse_ron(text).map_err(AudioTuningErrorKind::Parse)?;
        tuning.validate()?;
        Ok(tuning)
    }

    fn config_fallback() -> Option<Self> {
        Some(Self::fallback())
    }

    fn error_resource(error: AudioTuningErrorKind) -> AudioTuningError {
        AudioTuningError(error)
    }
}

/// Inserts [`AudioTuning`] (valid file or fallback) and, on error, [`AudioTuningError`].
pub fn plugin(app: &mut App) {
    install_config::<AudioTuning>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn embedded_file_equals_the_fallback() {
        assert_eq!(assert_embedded_is_valid::<AudioTuning>(), AudioTuning::fallback());
        assert_eq!(AudioTuning::fallback().validate(), Ok(()));
    }

    #[test]
    fn broken_text_gives_error_and_fallback() {
        let message = assert_broken_text_installs_error_and_fallback::<AudioTuning>();
        assert!(message.starts_with("cannot parse audio tuning"), "{message}");
    }

    #[test]
    fn bad_values_are_rejected_with_a_reason() {
        let reason = |tuning: AudioTuning| match tuning.validate() {
            Err(AudioTuningErrorKind::BadValue(what)) => what,
            other => panic!("expected BadValue, got {other:?}"),
        };
        let mut tuning = AudioTuning::fallback();
        tuning.limiter.ceiling_db = 1.0;
        assert!(reason(tuning).contains("ceiling_db"));
        let mut tuning = AudioTuning::fallback();
        tuning.lobby.cue = "nope".to_owned();
        assert!(reason(tuning).contains("lobby.cue"));
        let mut tuning = AudioTuning::fallback();
        tuning.lobby.fade_out_secs = f32::NAN;
        assert!(reason(tuning).contains("fades"));
        let mut tuning = AudioTuning::fallback();
        tuning.music.insert("bad".to_owned(), MusicCueDef { files: vec!["../secret.ogg".to_owned()], volume_db: 0.0 });
        assert!(reason(tuning).contains("\"bad\""));
        let mut tuning = AudioTuning::fallback();
        tuning.sound_cues.insert(SoundCue::Whoosh, "C:/x.ogg".to_owned());
        assert!(reason(tuning).contains("sound_cues"));
    }
}
