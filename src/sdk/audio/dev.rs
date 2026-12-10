//! Dev builds: a "dev audio: ..." log line every `audio.ron` `dev_log_secs` while the music deck is not idle (and
//! once when it settles), so a run can show that music plays and where the fades are without hearing it:
//! deck phase, sampler playing + playhead, fader level -> target, master peak (`dBFS`, after the bus faders).

use bevy::prelude::*;
use bevy_seedling::firewheel::nodes::peak_meter::PeakMeterState;
use bevy_seedling::node::AudioState;
use bevy_seedling::pool::Sampler;

use super::mixer::{MasterMeter, master_peak_db};
use super::music::{DeckPhase, MusicDeck};
use super::tuning::AudioTuning;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Last, log_deck);
}

fn log_deck(
    deck: Res<MusicDeck>,
    tuning: Res<AudioTuning>,
    time: Res<Time<Real>>,
    samplers: Query<&Sampler>,
    meters: Query<&AudioState<PeakMeterState<2>>, With<MasterMeter>>,
    mut since: Local<f32>,
    mut was_idle: Local<bool>,
) {
    let idle = matches!(deck.phase(), DeckPhase::Idle) && deck.fader().is_silent();
    *since += time.delta_secs();
    let settled = idle && !*was_idle;
    *was_idle = idle;
    if !(settled || (!idle && *since >= tuning.dev_log_secs)) {
        return;
    }
    *since = 0.0;
    let fader = deck.fader();
    let (playing, at) = match deck.phase() {
        DeckPhase::Playing { player, .. } => samplers
            .get(*player)
            .map_or((false, None), |sampler| (sampler.is_playing(), sampler.try_playhead_seconds().map(|secs| secs.0))),
        _ => (false, None),
    };
    let peak = master_peak_db(&meters).map_or_else(|| "n/a".to_owned(), |db| format!("{db:.1} dBFS"));
    info!(
        "dev audio: music cue={} phase={} playing={playing} at={} level={:.2} -> {:.2}, master peak {peak}",
        deck.wanted().or(deck.phase().cue()).unwrap_or("-"),
        deck.phase().name(),
        at.map_or_else(|| "-".to_owned(), |secs| format!("{secs:.1}s")),
        fader.level,
        fader.target,
    );
}
