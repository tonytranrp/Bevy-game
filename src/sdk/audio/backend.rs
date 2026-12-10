//! Whether the game opens an audio output (`bevy_seedling`'s cpal stream) at all: [`AudioOutput`].
//!
//! Seedling starts its stream in `PostStartup` and a failed start is a system error (the app would stop), so the
//! plugin is only added when an output device exists. Unit tests (`cfg(test)`, also CI without audio hardware)
//! and `SENTINEL_AUDIO=off` never open one. Without an output the mixer is not built and the music deck only keeps
//! its state (silent); nothing else changes.

use bevy::prelude::*;

/// Environment variable that turns the audio output off (`off`, `0` or `false`).
pub const AUDIO_ENV: &str = "SENTINEL_AUDIO";

/// The audio output decision, made once when the plugin is built.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum AudioOutput {
    /// Seedling runs: buses, limiter, players.
    Active,
    /// No output; the reason is logged once at startup.
    Off(String),
}

impl AudioOutput {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Active)
    }
}

/// Whether the env value asks for no audio. Pure.
pub fn env_says_off(value: Option<&str>) -> bool {
    value.is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"))
}

/// Decides the output: tests and `SENTINEL_AUDIO=off` never open one; otherwise only with a default output device.
pub fn detect() -> AudioOutput {
    if cfg!(test) {
        return AudioOutput::Off("unit tests never open an audio device".to_owned());
    }
    if env_says_off(std::env::var(AUDIO_ENV).ok().as_deref()) {
        return AudioOutput::Off(format!("{AUDIO_ENV} is off"));
    }
    if has_output_device() { AudioOutput::Active } else { AudioOutput::Off("no audio output device".to_owned()) }
}

fn has_output_device() -> bool {
    use bevy_seedling::firewheel::cpal::cpal::traits::HostTrait;
    bevy_seedling::firewheel::cpal::cpal::default_host().default_output_device().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_never_open_a_device_and_the_env_value_is_read_loosely() {
        assert!(!detect().is_active());
        assert!(env_says_off(Some(" OFF ")) && env_says_off(Some("0")) && env_says_off(Some("false")));
        assert!(!env_says_off(None) && !env_says_off(Some("on")) && !env_says_off(Some("")));
    }
}
