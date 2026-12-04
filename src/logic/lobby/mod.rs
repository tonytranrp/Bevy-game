//! Lobby rules for the hub: ready up, countdown, start.
//!
//! Flow (all through events, so UI, input, and later networking plug in the same way):
//! `ReadyToggleRequested` -> `ReadyChanged` -> (everyone ready) `AllPlayersReady` + `CountdownStarted`
//! -> `CountdownTick`... -> `MatchStarting` + `PlayRequested`.
//! Any un-ready during the countdown -> `CountdownCancelled`.
//! Requests are only handled once the hub's intro is over (`HubIntro::Ready`).

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::events::messages::{
    app::PlayRequested,
    lobby::{
        AllPlayersReady, CancelReadyRequested, CountdownCancelled, CountdownStarted, CountdownTick,
        LobbySlot, MatchStarting, ReadyChanged, ReadyToggleRequested,
    },
};
use crate::sdk::input::{HubBack, HubConfirm};
use crate::sdk::schedule::{AppState, GameSet, HubIntro};
use crate::utils::math::cast::{f32_to_u32_saturating, u32_to_f32};

/// The local player's seat.
pub const LOCAL_SLOT: LobbySlot = LobbySlot(0);

/// Tunables for the lobby.
#[derive(Resource, Debug, Clone, Copy)]
pub struct LobbySettings {
    pub countdown_seconds: u32,
}

impl Default for LobbySettings {
    fn default() -> Self {
        Self { countdown_seconds: 3 }
    }
}

/// Lobby state, only present while in the hub.
#[derive(Resource, Debug, Default)]
pub struct Lobby {
    /// Ready flag per seat (index = `LobbySlot.0`).
    pub ready: Vec<bool>,
    pub countdown: Option<Countdown>,
}

#[derive(Debug)]
pub struct Countdown {
    pub timer: Timer,
    pub last_whole_second: u32,
}

impl Lobby {
    pub fn is_ready(&self, slot: LobbySlot) -> bool {
        self.ready.get(usize::from(slot.0)).copied().unwrap_or(false)
    }

    fn all_ready(&self) -> bool {
        !self.ready.is_empty() && self.ready.iter().all(|r| *r)
    }

    /// Whole seconds left on the countdown, if one is running.
    pub fn seconds_left(&self) -> Option<u32> {
        self.countdown.as_ref().map(|c| c.last_whole_second)
    }
}

pub struct LobbyPlugin;

impl Plugin for LobbyPlugin {
    fn build(&self, app: &mut App) {
        let in_hub = in_state(HubIntro::Ready);
        app.init_resource::<LobbySettings>()
            .add_systems(OnEnter(AppState::MainMenu), open_lobby)
            .add_systems(OnExit(AppState::MainMenu), close_lobby)
            .add_observer(confirm_to_toggle)
            .add_observer(back_to_cancel)
            .add_systems(
                Update,
                (handle_ready_requests, tick_countdown)
                    .chain()
                    .in_set(GameSet::Logic)
                    .run_if(in_hub.and_then(resource_exists::<Lobby>)),
            );
    }
}

fn open_lobby(mut commands: Commands) {
    // One local seat for now; network seats would be added here.
    commands.insert_resource(Lobby { ready: vec![false], countdown: None });
}

fn close_lobby(mut commands: Commands) {
    commands.remove_resource::<Lobby>();
}

fn confirm_to_toggle(_confirm: On<Start<HubConfirm>>, mut requests: MessageWriter<ReadyToggleRequested>) {
    requests.write(ReadyToggleRequested { slot: LOCAL_SLOT });
}

fn back_to_cancel(_back: On<Start<HubBack>>, mut requests: MessageWriter<CancelReadyRequested>) {
    requests.write(CancelReadyRequested { slot: LOCAL_SLOT });
}

/// The single handler for ready / un-ready requests.
fn handle_ready_requests(
    mut toggles: MessageReader<ReadyToggleRequested>,
    mut cancels: MessageReader<CancelReadyRequested>,
    mut lobby: ResMut<Lobby>,
    settings: Res<LobbySettings>,
    mut changed: MessageWriter<ReadyChanged>,
    mut all_ready: MessageWriter<AllPlayersReady>,
    mut started: MessageWriter<CountdownStarted>,
    mut cancelled: MessageWriter<CountdownCancelled>,
) {
    let mut updates: Vec<(LobbySlot, bool)> = toggles.read().map(|t| (t.slot, !lobby.is_ready(t.slot))).collect();
    updates.extend(cancels.read().map(|c| (c.slot, false)));

    for (slot, ready) in updates {
        let Some(seat) = lobby.ready.get_mut(usize::from(slot.0)) else {
            continue;
        };
        if *seat == ready {
            continue;
        }
        *seat = ready;
        changed.write(ReadyChanged { slot, ready });
    }

    match (lobby.all_ready(), lobby.countdown.is_some()) {
        (true, false) => {
            let seconds = settings.countdown_seconds;
            lobby.countdown = Some(Countdown {
                timer: Timer::from_seconds(u32_to_f32(seconds), TimerMode::Once),
                last_whole_second: seconds,
            });
            all_ready.write(AllPlayersReady);
            started.write(CountdownStarted { seconds });
        }
        (false, true) => {
            lobby.countdown = None;
            cancelled.write(CountdownCancelled);
        }
        _ => {}
    }
}

fn tick_countdown(
    time: Res<Time>,
    mut lobby: ResMut<Lobby>,
    mut ticks: MessageWriter<CountdownTick>,
    mut starting: MessageWriter<MatchStarting>,
    mut play: MessageWriter<PlayRequested>,
) {
    let Some(countdown) = lobby.countdown.as_mut() else {
        return;
    };
    countdown.timer.tick(time.delta());
    let left = f32_to_u32_saturating(countdown.timer.remaining_secs().ceil());
    if left < countdown.last_whole_second {
        countdown.last_whole_second = left;
        ticks.write(CountdownTick { seconds_left: left });
    }
    if countdown.timer.is_finished() {
        lobby.countdown = None;
        starting.write(MatchStarting);
        play.write(PlayRequested);
    }
}
