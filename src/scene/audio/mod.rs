//! Music, ambience and cues through `sdk::audio`.
//!
//! The single handler of `SoundCueRequested` (front-end keyframes). Playback is a STUB in the
//! sdk wrapper (no sounds yet). Later: music.rs, ambience.rs.

use bevy::prelude::*;

use crate::events::messages::frontend::SoundCueRequested;
use crate::sdk::audio::play_cue;
use crate::sdk::schedule::GameSet;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        play_requested_cues
            .in_set(GameSet::Presentation)
            .run_if(on_message::<SoundCueRequested>),
    );
}

fn play_requested_cues(mut requests: MessageReader<SoundCueRequested>) {
    for request in requests.read() {
        play_cue(request.cue);
    }
}
