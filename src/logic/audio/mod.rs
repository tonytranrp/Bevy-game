//! Audio rules: which music plays when. The deck and the mixer are `sdk/audio`; the `MusicCueRequested` handler
//! is `scene/audio`.
//!
//! - `lobby_music.rs`: the lobby track over the boot screen, the title moment, the hand-off and the lobby; it
//!   fades out on `MatchStarting` or when the main menu is left, and back in when "Main menu" returns from a game.

mod lobby_music;

use bevy::prelude::*;

/// Audio rules.
pub fn plugin(app: &mut App) {
    app.add_plugins(lobby_music::plugin);
}
