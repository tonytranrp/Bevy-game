//! The music deck: one music cue at a time, looped whole, with a fader that fades in and out in real time.
//!
//! [`MusicDeck::request`] is the whole API (called by the `MusicCueRequested` handler in `scene/audio`):
//! `Some(cue)` at a fader level over `fade_secs`, or `None` = fade out and stop. A different cue replaces the
//! current one at once (crossfades on bar lines: planned, `Design/Audio/01_music_and_voice_plan.md` section 5).
//!
//! With an active output, [`drive_deck`] resolves the cue's first existing file (`audio.ron`), loads it, plays it
//! in the `MusicDeckPool` and writes the pool's gain. A missing file (the git-ignored `_local/` tracks on CI and
//! other machines) keeps the cue silent with one info log, never an error or a toast. The fade-in only advances
//! while the sample is actually playing (decoding can take a moment), so it is never cut short.

use std::collections::HashSet;

use bevy::asset::io::file::FileAssetReader;
use bevy::prelude::*;
use bevy_seedling::pool::Sampler;
use bevy_seedling::prelude::*;

use super::mixer::{MusicDeckPool, fader_gain};
use super::tuning::AudioTuning;

/// A level that moves toward a target at a fixed rate per second. Pure.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fader {
    /// Current fader position, 0..=1.
    pub level: f32,
    /// Where it is going, 0..=1.
    pub target: f32,
    /// Units per second (infinite = jump).
    pub rate: f32,
}

impl Fader {
    /// Heads for `target` so that it arrives in `secs` from the current level (0 s = at once).
    pub fn fade_to(&mut self, target: f32, secs: f32) {
        self.target = if target.is_finite() { target.clamp(0.0, 1.0) } else { 0.0 };
        let distance = (self.target - self.level).abs();
        self.rate = if secs.is_finite() && secs > 0.0 { distance / secs } else { f32::INFINITY };
    }

    /// Advances `dt` seconds. A rise only happens while `sounding` (nothing to hear yet = the fade-in waits); a
    /// fall always does.
    pub fn advance(&mut self, dt: f32, sounding: bool) {
        let gap = self.target - self.level;
        if gap > 0.0 && !sounding {
            return;
        }
        if !self.rate.is_finite() {
            self.level = self.target;
            return;
        }
        let step = self.rate * dt.max(0.0);
        self.level = if step >= gap.abs() { self.target } else { self.level + step * gap.signum() };
    }

    /// Silent and staying silent.
    pub fn is_silent(&self) -> bool {
        self.level <= 0.0 && self.target <= 0.0
    }
}

/// What the deck is doing with its cue.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum DeckPhase {
    /// Nothing loaded or playing.
    #[default]
    Idle,
    /// The file is loading (`path`).
    Loading { cue: String, path: String, handle: Handle<AudioSample> },
    /// The player entity exists (it may still wait for a sampler).
    Playing { cue: String, path: String, player: Entity },
    /// No file for the cue (or it failed to load): silent until another cue is asked for.
    Missing { cue: String },
}

impl DeckPhase {
    /// The cue this phase is about.
    pub fn cue(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Loading { cue, .. } | Self::Playing { cue, .. } | Self::Missing { cue } => Some(cue),
        }
    }

    /// Short name for logs.
    #[cfg(feature = "dev")]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Loading { .. } => "loading",
            Self::Playing { .. } => "playing",
            Self::Missing { .. } => "missing",
        }
    }
}

/// The music deck (see the module doc).
#[derive(Resource, Debug, Default)]
pub struct MusicDeck {
    /// The cue that should be heard (`None` = fade out, then stop).
    wanted: Option<String>,
    fader: Fader,
    phase: DeckPhase,
    /// Cues whose missing file was already logged (once per session).
    reported: HashSet<String>,
}

impl MusicDeck {
    /// Plays `cue` at fader `level` reached over `fade_secs`, or (`None`) fades out over `fade_secs` and stops.
    pub fn request(&mut self, cue: Option<&str>, level: f32, fade_secs: f32) {
        match cue {
            None => {
                self.wanted = None;
                self.fader.fade_to(0.0, fade_secs);
            }
            Some(cue) => {
                if self.phase.cue().is_some_and(|current| current != cue) {
                    // Another cue: it replaces the current one at once.
                    self.fader.level = 0.0;
                }
                self.wanted = Some(cue.to_owned());
                self.fader.fade_to(level, fade_secs);
            }
        }
    }

    /// The cue that should be heard.
    #[cfg(any(test, feature = "dev"))]
    pub fn wanted(&self) -> Option<&str> {
        self.wanted.as_deref()
    }

    #[cfg(any(test, feature = "dev"))]
    pub fn fader(&self) -> Fader {
        self.fader
    }

    #[cfg(feature = "dev")]
    pub fn phase(&self) -> &DeckPhase {
        &self.phase
    }

    /// First call for `cue` in this session: whether to log its missing file.
    fn first_report(&mut self, cue: &str) -> bool {
        self.reported.insert(cue.to_owned())
    }
}

/// Marks the deck's sample player.
#[derive(Component, Debug)]
pub struct MusicDeckPlayer;

/// Whether `path` (relative to `assets/`) exists as a file where Bevy's file source reads assets.
pub fn asset_file_exists(path: &str) -> bool {
    FileAssetReader::new("assets").root_path().join(path).is_file()
}

/// The deck's state machine and gain (active output only, `PostUpdate`).
pub(super) fn drive_deck(
    mut deck: ResMut<MusicDeck>,
    mut commands: Commands,
    tuning: Res<AudioTuning>,
    asset_server: Res<AssetServer>,
    samples: Res<Assets<AudioSample>>,
    time: Res<Time<Real>>,
    players: Query<Option<&Sampler>, With<MusicDeckPlayer>>,
    mut pool: Query<&mut VolumeNode, With<SamplerPool<MusicDeckPool>>>,
) {
    let deck = &mut *deck;
    // A cue change, or a stop that has faded out: drop the current player.
    let stale = deck.phase.cue().is_some_and(|cue| deck.wanted.as_deref() != Some(cue));
    if stale && (deck.wanted.is_some() || deck.fader.is_silent()) {
        if let DeckPhase::Playing { player, .. } = deck.phase {
            commands.entity(player).despawn();
        }
        deck.phase = DeckPhase::Idle;
    }

    if matches!(deck.phase, DeckPhase::Idle)
        && let Some(cue) = deck.wanted.clone()
    {
        deck.phase = resolve(deck, &cue, &tuning, &asset_server);
    }

    if let DeckPhase::Loading { cue, path, handle } = &deck.phase {
        if samples.contains(handle) {
            let player = commands
                .spawn((
                    MusicDeckPool,
                    SamplePlayer::new(handle.clone()).looping(),
                    SamplePriority(100),
                    MusicDeckPlayer,
                ))
                .id();
            debug!("music: {cue} starts ({path})");
            deck.phase = DeckPhase::Playing { cue: cue.clone(), path: path.clone(), player };
        } else if asset_server.load_state(handle).is_failed() {
            warn!("music: {path} failed to load; the {cue} cue stays silent");
            deck.phase = DeckPhase::Missing { cue: cue.clone() };
        }
    }

    let sounding = match deck.phase {
        DeckPhase::Playing { player, .. } => players.get(player).ok().flatten().is_some_and(Sampler::is_playing),
        _ => false,
    };
    deck.fader.advance(time.delta_secs(), sounding);

    let trim_db = deck.phase.cue().and_then(|cue| tuning.music.get(cue)).map_or(0.0, |def| def.volume_db);
    let volume = deck_volume(deck.fader.level, trim_db);
    for mut node in &mut pool {
        if node.volume != volume {
            node.volume = volume;
        }
    }
}

/// The pool gain for a fader `level` and a cue trim. Pure.
pub fn deck_volume(level: f32, trim_db: f32) -> Volume {
    let amp = fader_gain(level).amp();
    if amp <= 0.0 { Volume::SILENT } else { Volume::Decibels(20.0 * amp.log10() + trim_db) }
}

/// The phase for a newly wanted `cue`: loading its first existing file, or missing (logged once).
fn resolve(deck: &mut MusicDeck, cue: &str, tuning: &AudioTuning, asset_server: &AssetServer) -> DeckPhase {
    let Some(def) = tuning.music.get(cue) else {
        if deck.first_report(cue) {
            warn!("music: no cue {cue:?} in audio.ron; nothing plays");
        }
        return DeckPhase::Missing { cue: cue.to_owned() };
    };
    if let Some(path) = def.files.iter().find(|path| asset_file_exists(path)) {
        return DeckPhase::Loading { cue: cue.to_owned(), path: path.clone(), handle: asset_server.load(path) };
    }
    if deck.first_report(cue) {
        info!("music: no file for the {cue} cue (looked for {:?}); it stays silent", def.files);
    }
    DeckPhase::Missing { cue: cue.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_in_waits_for_sound_and_a_fade_out_never_does() {
        let mut fader = Fader::default();
        fader.fade_to(1.0, 2.0);
        fader.advance(1.0, false);
        assert!(fader.level.abs() < 1e-6, "nothing to hear yet: the fade-in waits");
        fader.advance(1.0, true);
        assert!((fader.level - 0.5).abs() < 1e-6);
        fader.advance(5.0, true);
        assert!((fader.level - 1.0).abs() < 1e-6, "arrives and stops at the target");
        fader.fade_to(0.0, 2.0);
        fader.advance(1.0, false);
        assert!((fader.level - 0.5).abs() < 1e-6, "falls without sound too");
        fader.advance(1.0, false);
        assert!(fader.is_silent());
        fader.fade_to(0.8, 0.0);
        fader.advance(0.0, true);
        assert!((fader.level - 0.8).abs() < 1e-6, "0 s = at once");
    }

    #[test]
    fn requests_set_the_cue_and_a_stop_keeps_it_until_silent() {
        let mut deck = MusicDeck::default();
        deck.request(Some("lobby"), 0.85, 4.0);
        assert_eq!(deck.wanted(), Some("lobby"));
        assert!((deck.fader().target - 0.85).abs() < 1e-6);
        deck.fader.level = 0.85;
        deck.request(None, 0.0, 2.0);
        assert_eq!(deck.wanted(), None);
        assert!((deck.fader().rate - 0.425).abs() < 1e-6, "0.85 over 2 s");
        // Another cue while one plays starts the new one from silence.
        deck.phase = DeckPhase::Missing { cue: "lobby".to_owned() };
        deck.request(Some("valley"), 1.0, 1.0);
        assert!(deck.fader().level.abs() < 1e-6);
        assert!(deck.first_report("lobby") && !deck.first_report("lobby"));
    }

    #[test]
    fn deck_volume_applies_the_trim_and_silence_stays_silent() {
        assert_eq!(deck_volume(0.0, 3.0), Volume::SILENT);
        assert!((deck_volume(1.0, -6.0).decibels() + 6.0).abs() < 1e-3);
        assert!(deck_volume(0.85, 0.0).decibels() < -5.0);
    }

    #[test]
    fn missing_files_are_reported() {
        assert!(!asset_file_exists("Audio/Music/_local/definitely_not_here.ogg"));
        assert!(asset_file_exists("config/audio.ron"));
    }
}
