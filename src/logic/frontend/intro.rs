//! The lobby intro: `HubIntro::Cinematic` announces `HandoffStarted`; the cinematic's
//! `HandoffFinished` (or, if it never comes, the watchdog after `handoff_timeout_secs`) makes the
//! lobby interactive (`HubIntro::Ready`). Nothing here skips the cinematic: input is ignored
//! while it plays (the hub context and buttons are only active in `Ready`).

use bevy::prelude::*;

use crate::events::messages::frontend::{HandoffFinished, HandoffStarted};
use crate::sdk::assets::frontend::FrontEndTuning;
use crate::sdk::schedule::{GameSet, HubIntro};

/// When the running cinematic started (real seconds). Only present in `HubIntro::Cinematic`.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct HandoffWatchdog {
    pub started_at_secs: f32,
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(HubIntro::Cinematic), start_handoff)
        .add_systems(OnExit(HubIntro::Cinematic), stop_watchdog)
        .add_systems(
            Update,
            finish_handoff
                .in_set(GameSet::Logic)
                .run_if(in_state(HubIntro::Cinematic)),
        );
}

fn start_handoff(mut commands: Commands, time: Res<Time<Real>>, mut started: MessageWriter<HandoffStarted>) {
    commands.insert_resource(HandoffWatchdog { started_at_secs: time.elapsed_secs() });
    started.write(HandoffStarted);
}

fn stop_watchdog(mut commands: Commands) {
    commands.remove_resource::<HandoffWatchdog>();
}

/// The single reader that turns the cinematic's end into `HubIntro::Ready`.
fn finish_handoff(
    time: Res<Time<Real>>,
    tuning: Option<Res<FrontEndTuning>>,
    watchdog: Option<Res<HandoffWatchdog>>,
    mut finished: MessageReader<HandoffFinished>,
    mut next: ResMut<NextState<HubIntro>>,
) {
    let done = finished.read().count() > 0;
    let timeout = tuning.map_or(0.0, |tuning| tuning.handoff_timeout_secs);
    let overdue = watchdog.is_some_and(|watchdog| time.elapsed_secs() - watchdog.started_at_secs >= timeout);
    if overdue && !done {
        warn!("the hand-off cinematic did not finish within {timeout} s: the lobby is made ready anyway");
    }
    if done || overdue {
        next.set_if_different(HubIntro::Ready);
    }
}
