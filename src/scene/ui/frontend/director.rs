//! The director: one `AnimationPlayer` + `AnimationGraph` that plays the front-end clips built
//! from `frontend.ron` (title moment, prompt pulse, hand-off, and the reduced-motion variants).
//!
//! - `OnEnter(FrontEnd)`: builds the clips and the graph, spawns the director and the drivers
//!   (boot values in `Boot`, lobby values on the return trip).
//! - `TitleMomentStarted`: plays the title moment (and the looping prompt pulse).
//! - `HandoffStarted`: plays the hand-off (stops the others; their values stay where they ended).
//! - `OnEnter(HubIntro::Ready)`: stops everything and snaps every driver to its lobby value.

use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex};
use bevy::prelude::*;

use crate::events::messages::frontend::{HandoffFinished, HandoffStarted, TitleMomentStarted};
use crate::events::triggers::frontend::FrontEndKeyframe;
use crate::sdk::animation::EasedTrack;
use crate::sdk::assets::frontend::{Channel, FrontEndTuning, Timeline};
use crate::sdk::schedule::{AppState, FrontEnd, GameSet, HubIntro};
use crate::sdk::settings::AccessibilitySettings;

use super::drivers::{AllDrivers, add_channel_track, spawn_drivers};

/// The graph nodes of the front-end clips (on the director entity).
#[derive(Component, Debug, Clone, Copy)]
pub struct FrontEndDirector {
    pub title: AnimationNodeIndex,
    pub pulse: AnimationNodeIndex,
    pub handoff: AnimationNodeIndex,
    pub reduced_title: AnimationNodeIndex,
    pub reduced_handoff: AnimationNodeIndex,
}

impl FrontEndDirector {
    fn title_nodes(&self, reduced_motion: bool) -> (AnimationNodeIndex, Option<AnimationNodeIndex>) {
        if reduced_motion { (self.reduced_title, None) } else { (self.title, Some(self.pulse)) }
    }

    fn handoff_node(&self, reduced_motion: bool) -> AnimationNodeIndex {
        if reduced_motion { self.reduced_handoff } else { self.handoff }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(FrontEnd), spawn_director)
        .add_systems(OnEnter(HubIntro::Ready), settle_in_lobby)
        .add_systems(
            Update,
            (
                play_title_moment.run_if(on_message::<TitleMomentStarted>),
                play_handoff.run_if(on_message::<HandoffStarted>),
            )
                .in_set(GameSet::Presentation),
        );
}

/// Pure: one clip from a validated timeline (tracks, keyframe events, duration).
pub fn build_clip(timeline: &Timeline) -> AnimationClip {
    let mut clip = AnimationClip::default();
    for track in &timeline.tracks {
        let Some(curve) = EasedTrack::new(track.keys.clone()) else {
            continue;
        };
        add_channel_track(&mut clip, track.channel, curve);
    }
    for event in &timeline.events {
        clip.add_event(event.at, FrontEndKeyframe { cue: event.cue });
    }
    clip.set_duration(timeline.duration);
    clip
}

fn spawn_director(
    mut commands: Commands,
    tuning: Res<FrontEndTuning>,
    state: Res<State<AppState>>,
    mut clips: ResMut<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let timelines = &tuning.timelines;
    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let mut node = |timeline: &Timeline| graph.add_clip(clips.add(build_clip(timeline)), 1.0, root);
    let director = FrontEndDirector {
        title: node(&timelines.title_moment),
        pulse: node(&timelines.prompt_pulse),
        handoff: node(&timelines.handoff),
        reduced_title: node(&timelines.reduced_title_moment),
        reduced_handoff: node(&timelines.reduced_handoff),
    };
    let entity = commands
        .spawn((
            Name::new("Front-end director"),
            director,
            AnimationPlayer::default(),
            AnimationGraphHandle(graphs.add(graph)),
            DespawnOnExit(FrontEnd),
        ))
        .id();
    // Boot starts at the loading look; the return trip at the end of the cinematic.
    if *state.get() == AppState::Boot {
        spawn_drivers(&mut commands, entity, Channel::boot_rest);
    } else {
        spawn_drivers(&mut commands, entity, Channel::lobby_rest);
    }
}

fn play_title_moment(
    mut started: MessageReader<TitleMomentStarted>,
    a11y: Res<AccessibilitySettings>,
    mut directors: Query<(&FrontEndDirector, &mut AnimationPlayer)>,
) {
    if started.read().count() == 0 {
        return;
    }
    for (director, mut player) in &mut directors {
        let (title, pulse) = director.title_nodes(a11y.reduced_motion);
        player.stop_all();
        player.start(title);
        if let Some(pulse) = pulse {
            player.start(pulse).repeat();
        }
    }
}

/// Plays the hand-off. Without a director (should not happen) the hand-off finishes at once,
/// so the flow can never get stuck.
fn play_handoff(
    mut started: MessageReader<HandoffStarted>,
    a11y: Res<AccessibilitySettings>,
    mut directors: Query<(&FrontEndDirector, &mut AnimationPlayer)>,
    mut finished: MessageWriter<HandoffFinished>,
) {
    if started.read().count() == 0 {
        return;
    }
    if directors.is_empty() {
        warn!("no front-end director: the hand-off finishes at once");
        finished.write(HandoffFinished);
        return;
    }
    for (director, mut player) in &mut directors {
        player.stop_all();
        player.start(director.handoff_node(a11y.reduced_motion));
    }
}

/// The lobby is ready: whatever happened (cinematic, watchdog, return trip), show the lobby look.
fn settle_in_lobby(mut directors: Query<&mut AnimationPlayer, With<FrontEndDirector>>, mut drivers: AllDrivers) {
    for mut player in &mut directors {
        player.stop_all();
    }
    drivers.snap(Channel::lobby_rest);
}
