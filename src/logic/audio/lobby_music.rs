//! Lobby music rules (`audio.ron` `lobby`): the wanted [`LobbyMusic`] follows the app state, and every change
//! sends one `MusicCueRequested` with the matching fade.
//!
//! | State | Music |
//! |---|---|
//! | `Boot` (loading screen, title moment) | intro level, faded in from silence |
//! | `MainMenu` (hand-off cinematic, lobby) | full level (from the intro: over the hand-off; from silence: return fade) |
//! | `MainMenu` after `MatchStarting` | off (fade out) |
//! | anything else (loading, in game, paused) | off (fade out) |
//!
//! The pause menu never plays it: pausing happens in game, where the lobby music is already off.

use bevy::prelude::*;

use crate::events::messages::audio::MusicCueRequested;
use crate::events::messages::lobby::MatchStarting;
use crate::sdk::audio::AudioTuning;
use crate::sdk::audio::tuning::LobbyMusicTuning;
use crate::sdk::schedule::AppState;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, follow_state);
}

/// What the lobby music should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyMusic {
    #[default]
    Off,
    Intro,
    Full,
}

/// The wanted music in `state` (`match_starting`: `MatchStarting` arrived during this main-menu visit). Pure.
pub fn wanted(state: AppState, match_starting: bool) -> LobbyMusic {
    match state {
        AppState::Boot => LobbyMusic::Intro,
        AppState::MainMenu if !match_starting => LobbyMusic::Full,
        _ => LobbyMusic::Off,
    }
}

/// The order for going from `from` to `to` (`None` = no change). Pure.
pub fn order(from: LobbyMusic, to: LobbyMusic, tuning: &LobbyMusicTuning) -> Option<MusicCueRequested> {
    let play = |level: f32, fade_secs: f32| MusicCueRequested { cue: Some(tuning.cue.clone()), level, fade_secs };
    match (from, to) {
        _ if from == to => None,
        (_, LobbyMusic::Off) => Some(MusicCueRequested { cue: None, level: 0.0, fade_secs: tuning.fade_out_secs }),
        (_, LobbyMusic::Intro) => Some(play(tuning.intro_level, tuning.boot_fade_in_secs)),
        (LobbyMusic::Intro, LobbyMusic::Full) => Some(play(tuning.full_level, tuning.ready_fade_secs)),
        (_, LobbyMusic::Full) => Some(play(tuning.full_level, tuning.return_fade_in_secs)),
    }
}

/// Sends an order whenever the wanted music changes.
fn follow_state(
    state: Res<State<AppState>>,
    tuning: Res<AudioTuning>,
    mut starting: MessageReader<MatchStarting>,
    mut orders: MessageWriter<MusicCueRequested>,
    mut match_starting: Local<bool>,
    mut current: Local<LobbyMusic>,
) {
    let state = *state.get();
    let started = starting.read().count() > 0;
    *match_starting = state == AppState::MainMenu && (*match_starting || started);
    let next = wanted(state, *match_starting);
    if let Some(order) = order(*current, next, &tuning.lobby) {
        orders.write(order);
    }
    *current = next;
}

#[cfg(test)]
mod tests {
    use bevy::ecs::message::MessageCursor;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimePlugin;

    use super::*;
    use crate::events::EventsPlugin;
    use crate::sdk::schedule::HubIntro;
    use crate::sdk::schedule::SchedulePlugin;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn the_table_holds() {
        assert_eq!(wanted(AppState::Boot, false), LobbyMusic::Intro);
        assert_eq!(wanted(AppState::MainMenu, false), LobbyMusic::Full);
        assert_eq!(wanted(AppState::MainMenu, true), LobbyMusic::Off);
        for state in [AppState::LoadingGame, AppState::InGame, AppState::LoadingRegion] {
            assert_eq!(wanted(state, false), LobbyMusic::Off);
        }
        let tuning = AudioTuning::fallback().lobby;
        assert_eq!(order(LobbyMusic::Full, LobbyMusic::Full, &tuning), None);
        let intro = order(LobbyMusic::Off, LobbyMusic::Intro, &tuning).expect("fade in");
        assert_eq!((intro.cue.as_deref(), intro.fade_secs), (Some("lobby"), tuning.boot_fade_in_secs));
        let full = order(LobbyMusic::Intro, LobbyMusic::Full, &tuning).expect("swell");
        assert_eq!((full.level, full.fade_secs), (tuning.full_level, tuning.ready_fade_secs));
        let back = order(LobbyMusic::Off, LobbyMusic::Full, &tuning).expect("return");
        assert_exact_eq!(back.fade_secs, tuning.return_fade_in_secs);
        let off = order(LobbyMusic::Full, LobbyMusic::Off, &tuning).expect("fade out");
        assert_eq!((off.cue, off.fade_secs), (None, tuning.fade_out_secs));
    }

    fn music_app() -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, TimePlugin))
            .add_plugins((SchedulePlugin, EventsPlugin))
            .insert_resource(AudioTuning::fallback())
            .add_plugins(plugin);
        app
    }

    fn orders(app: &App, cursor: &mut MessageCursor<MusicCueRequested>) -> Vec<MusicCueRequested> {
        cursor.read(app.world().resource::<Messages<MusicCueRequested>>()).cloned().collect()
    }

    fn go(app: &mut App, state: AppState) {
        app.world_mut().resource_mut::<NextState<AppState>>().set(state);
        app.update();
    }

    #[test]
    fn boot_lobby_match_game_and_back_send_one_order_per_change() {
        let mut app = music_app();
        let mut cursor = MessageCursor::<MusicCueRequested>::default();
        let tuning = AudioTuning::fallback().lobby;
        app.update();
        let boot = orders(&app, &mut cursor);
        assert_eq!(boot.len(), 1);
        assert_eq!((boot[0].level, boot[0].fade_secs), (tuning.intro_level, tuning.boot_fade_in_secs));
        app.update();
        assert!(orders(&app, &mut cursor).is_empty(), "no repeats while nothing changes");

        go(&mut app, AppState::MainMenu);
        app.world_mut().resource_mut::<NextState<HubIntro>>().set(HubIntro::Ready);
        app.update();
        let lobby = orders(&app, &mut cursor);
        assert_eq!(lobby.len(), 1, "{lobby:?}");
        assert_eq!((lobby[0].level, lobby[0].fade_secs), (tuning.full_level, tuning.ready_fade_secs));

        app.world_mut().resource_mut::<Messages<MatchStarting>>().write(MatchStarting);
        app.update();
        let out = orders(&app, &mut cursor);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].cue.clone(), out[0].fade_secs), (None, tuning.fade_out_secs));

        go(&mut app, AppState::LoadingGame);
        go(&mut app, AppState::InGame);
        assert!(orders(&app, &mut cursor).is_empty(), "already off: loading and the game (and its pause) stay silent");

        // "Main menu" from the pause menu: straight to the lobby, faded back in.
        go(&mut app, AppState::MainMenu);
        let back = orders(&app, &mut cursor);
        assert_eq!(back.len(), 1);
        assert_eq!((back[0].level, back[0].fade_secs), (tuning.full_level, tuning.return_fade_in_secs));
    }
}
