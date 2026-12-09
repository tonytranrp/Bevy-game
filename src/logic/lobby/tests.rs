//! Headless tests of the lobby rules: ready toggle, countdown ticks, cancel, start, the intro
//! gate, unknown seats, the tuning, and the hub input observers.

use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};

use super::*;
use crate::events::EventsPlugin;
use crate::sdk::input::prelude::TriggerState;
use crate::sdk::schedule::SchedulePlugin;

/// Time per `app.update()`.
const FRAME: Duration = Duration::from_millis(250);

/// Lobby rules only, in `MainMenu` with the intro `intro`.
fn lobby_app(countdown_seconds: u32, intro: HubIntro) -> App {
    let mut app = App::new();
    app.add_plugins((StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin))
        .insert_resource(LobbyTuning { version: 1, countdown_seconds })
        .add_plugins(LobbyPlugin);
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.world_mut().resource_mut::<NextState<HubIntro>>().set(intro);
    app.update();
    app
}

fn send<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message + Clone>(app: &App, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor.read(app.world().resource::<Messages<M>>()).cloned().collect()
}

fn ready(app: &App) -> bool {
    app.world().resource::<Lobby>().is_ready(LOCAL_SLOT)
}

#[test]
fn lobby_opens_with_the_hub_and_closes_with_it() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let lobby = app.world().resource::<Lobby>();
    assert_eq!(lobby.ready, [false]);
    assert!(lobby.countdown.is_none());
    assert_eq!(lobby.seconds_left(), None);

    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::LoadingGame);
    app.update();
    assert!(!app.world().contains_resource::<Lobby>());
}

#[test]
fn ready_starts_the_countdown_which_ticks_then_starts_the_match() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut changed = MessageCursor::<ReadyChanged>::default();
    let mut all = MessageCursor::<AllPlayersReady>::default();
    let mut started = MessageCursor::<CountdownStarted>::default();
    let mut ticks = MessageCursor::<CountdownTick>::default();
    let mut starting = MessageCursor::<MatchStarting>::default();
    let mut play = MessageCursor::<PlayRequested>::default();

    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    let facts = drain(&app, &mut changed);
    assert_eq!(facts.len(), 1);
    assert!(facts[0].ready && facts[0].slot == LOCAL_SLOT);
    assert_eq!(drain(&app, &mut all).len(), 1);
    assert_eq!(drain(&app, &mut started).iter().map(|s| s.seconds).collect::<Vec<_>>(), [3]);
    assert!(ready(&app));

    let (mut seen_ticks, mut starts, mut plays) = (Vec::new(), 0, 0);
    for _ in 0..20 {
        app.update();
        seen_ticks.extend(drain(&app, &mut ticks).iter().map(|tick| tick.seconds_left));
        starts += drain(&app, &mut starting).len();
        plays += drain(&app, &mut play).len();
    }
    assert_eq!(seen_ticks, [2, 1, 0], "one tick per whole second");
    assert_eq!((starts, plays), (1, 1), "MatchStarting and PlayRequested exactly once");
    let lobby = app.world().resource::<Lobby>();
    assert!(lobby.countdown.is_none() && lobby.started, "no second countdown while the game loads");

    // Ready changes after the start are ignored.
    let mut changed = MessageCursor::<ReadyChanged>::default();
    send(&mut app, CancelReadyRequested { slot: LOCAL_SLOT });
    app.update();
    assert!(drain(&app, &mut changed).is_empty());
}

#[test]
fn countdown_takes_the_configured_time() {
    let mut app = lobby_app(2, HubIntro::Ready);
    let mut play = MessageCursor::<PlayRequested>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    let mut frames = 0;
    while drain(&app, &mut play).is_empty() {
        app.update();
        frames += 1;
        assert!(frames < 50, "no PlayRequested");
    }
    // 2 s at 0.25 s per frame: the toggle frame ticks the first 0.25 s, 7 more finish it.
    assert_eq!(frames, 7);
}

#[test]
fn cancel_during_the_countdown_stops_it() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut changed = MessageCursor::<ReadyChanged>::default();
    let mut cancelled = MessageCursor::<CountdownCancelled>::default();
    let mut play = MessageCursor::<PlayRequested>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    let mut facts = drain(&app, &mut changed);
    app.update();
    send(&mut app, CancelReadyRequested { slot: LOCAL_SLOT });
    app.update();
    facts.extend(drain(&app, &mut changed));
    assert_eq!(facts.iter().map(|fact| fact.ready).collect::<Vec<_>>(), [true, false]);
    assert_eq!(drain(&app, &mut cancelled).len(), 1);
    assert!(app.world().resource::<Lobby>().countdown.is_none());
    for _ in 0..20 {
        app.update();
    }
    assert!(drain(&app, &mut play).is_empty(), "a cancelled countdown never starts the match");

    // Cancel while not ready: nothing to report.
    send(&mut app, CancelReadyRequested { slot: LOCAL_SLOT });
    app.update();
    assert!(drain(&app, &mut changed).is_empty());
    assert!(drain(&app, &mut cancelled).is_empty());
}

#[test]
fn toggle_twice_un_readies_and_cancels() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut cancelled = MessageCursor::<CountdownCancelled>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    assert!(!ready(&app));
    assert_eq!(drain(&app, &mut cancelled).len(), 1);
}

#[test]
fn two_toggles_in_one_frame_count_once() {
    // Both toggles read the state at the start of the frame: the seat becomes ready once.
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut changed = MessageCursor::<ReadyChanged>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    assert_eq!(drain(&app, &mut changed).len(), 1);
    assert!(ready(&app));
}

#[test]
fn unknown_seats_are_ignored() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut changed = MessageCursor::<ReadyChanged>::default();
    let mut started = MessageCursor::<CountdownStarted>::default();
    send(&mut app, ReadyToggleRequested { slot: LobbySlot(7) });
    send(&mut app, CancelReadyRequested { slot: LobbySlot(9) });
    app.update();
    assert!(drain(&app, &mut changed).is_empty());
    assert!(drain(&app, &mut started).is_empty());
    assert!(!ready(&app));
}

#[test]
fn requests_during_the_intro_cinematic_are_ignored() {
    let mut app = lobby_app(3, HubIntro::Cinematic);
    let mut changed = MessageCursor::<ReadyChanged>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().resource_mut::<NextState<HubIntro>>().set(HubIntro::Ready);
    app.update();
    app.update();
    assert!(drain(&app, &mut changed).is_empty(), "the request expired while the cinematic played");
    assert!(!ready(&app));
}

#[test]
fn hub_input_observers_send_the_orders() {
    let mut app = lobby_app(3, HubIntro::Ready);
    let mut toggles = MessageCursor::<ReadyToggleRequested>::default();
    let mut cancels = MessageCursor::<CancelReadyRequested>::default();
    let context = app.world_mut().spawn_empty().id();
    let action = app.world_mut().spawn_empty().id();
    app.world_mut().trigger(Start::<HubConfirm> { context, action, value: true, state: TriggerState::Fired });
    app.world_mut().trigger(Start::<HubBack> { context, action, value: true, state: TriggerState::Fired });
    assert_eq!(drain(&app, &mut toggles).iter().map(|t| t.slot).collect::<Vec<_>>(), [LOCAL_SLOT]);
    assert_eq!(drain(&app, &mut cancels).iter().map(|c| c.slot).collect::<Vec<_>>(), [LOCAL_SLOT]);
}

#[test]
fn countdown_falls_back_without_tuning() {
    let mut app = App::new();
    app.add_plugins((StatesPlugin, TimePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((SchedulePlugin, EventsPlugin, LobbyPlugin));
    app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    app.update();
    let mut started = MessageCursor::<CountdownStarted>::default();
    send(&mut app, ReadyToggleRequested { slot: LOCAL_SLOT });
    app.update();
    assert_eq!(
        drain(&app, &mut started).iter().map(|s| s.seconds).collect::<Vec<_>>(),
        [LobbyTuning::fallback().countdown_seconds]
    );
}

#[test]
fn lobby_helpers() {
    let lobby = Lobby { ready: vec![true, false], countdown: None, started: false };
    assert!(lobby.is_ready(LobbySlot(0)));
    assert!(!lobby.is_ready(LobbySlot(1)));
    assert!(!lobby.is_ready(LobbySlot(200)));
    assert!(!lobby.all_ready());
    assert!(Lobby { ready: vec![true, true], countdown: None, started: false }.all_ready());
    assert!(!Lobby::default().all_ready(), "an empty lobby is never ready");
}
