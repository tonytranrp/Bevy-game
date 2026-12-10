//! Music and cues through `sdk::audio` (the mixer, the music deck, the cue player).
//!
//! - The single handler of `MusicCueRequested` (sent by the lobby music rules in `logic/audio`): it drives the
//!   music deck.
//! - The single handler of `SoundCueRequested` (front-end keyframes): one-shot cues on the interface bus, silent
//!   until `audio.ron` lists a file for the cue.
//!
//! Both run in every state (the lobby music fades over state changes). Later: ambience.rs.

use bevy::prelude::*;

use crate::events::messages::audio::MusicCueRequested;
use crate::events::messages::frontend::SoundCueRequested;
use crate::sdk::audio::{MusicDeck, SoundCuePlayer};
use crate::sdk::schedule::GameSet;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            play_requested_cues.run_if(on_message::<SoundCueRequested>),
            play_requested_music.run_if(on_message::<MusicCueRequested>),
        )
            .in_set(GameSet::Presentation),
    );
}

fn play_requested_cues(mut requests: MessageReader<SoundCueRequested>, mut cues: SoundCuePlayer) {
    for request in requests.read() {
        cues.play(request.cue);
    }
}

fn play_requested_music(mut requests: MessageReader<MusicCueRequested>, mut deck: ResMut<MusicDeck>) {
    for request in requests.read() {
        debug!("music request: {:?} level {:.2} over {:.1} s", request.cue, request.level, request.fade_secs);
        deck.request(request.cue.as_deref(), request.level, request.fade_secs);
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::events::EventsPlugin;
    use crate::sdk::audio::{AudioOutput, AudioTuning};
    use crate::sdk::schedule::SchedulePlugin;

    #[test]
    fn music_orders_reach_the_deck_and_cues_without_files_stay_silent() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .add_plugins((SchedulePlugin, EventsPlugin))
            .insert_resource(AudioTuning::fallback())
            .insert_resource(AudioOutput::Off("test".to_owned()))
            .init_resource::<MusicDeck>()
            .add_plugins(plugin);
        app.world_mut().resource_mut::<Messages<MusicCueRequested>>().write(MusicCueRequested {
            cue: Some("lobby".to_owned()),
            level: 0.85,
            fade_secs: 4.0,
        });
        app.world_mut()
            .resource_mut::<Messages<SoundCueRequested>>()
            .write(SoundCueRequested { cue: crate::sdk::assets::frontend::SoundCue::Whoosh });
        app.update();
        let deck = app.world().resource::<MusicDeck>();
        assert_eq!(deck.wanted(), Some("lobby"));
        assert!((deck.fader().target - 0.85).abs() < 1e-6);
    }
}
