//! The hub lobby: players get ready, a countdown runs, the match starts.
//! Built for several players; today there is one local slot.

use bevy::prelude::*;

/// A lobby seat (0 = the local player).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LobbySlot(pub u8);

/// Order: flip a player's ready state (Ready button, Enter, gamepad A).
#[derive(Message, Debug, Clone, Copy)]
pub struct ReadyToggleRequested {
    pub slot: LobbySlot,
}

/// Order: un-ready a player (Esc / gamepad B while ready).
#[derive(Message, Debug, Clone, Copy)]
pub struct CancelReadyRequested {
    pub slot: LobbySlot,
}

/// Fact: a player became ready or not ready.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct ReadyChanged {
    pub slot: LobbySlot,
    pub ready: bool,
}

/// Fact: every seated player is ready.
#[derive(Message, Debug, Clone, Copy)]
pub struct AllPlayersReady;

/// Fact: the start countdown began.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct CountdownStarted {
    pub seconds: u32,
}

/// Fact: the countdown reached a new whole second.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct CountdownTick {
    pub seconds_left: u32,
}

/// Fact: someone un-readied, the countdown stopped.
#[derive(Message, Debug, Clone, Copy)]
pub struct CountdownCancelled;

/// Fact: the countdown finished; the game is about to load.
#[derive(Message, Debug, Clone, Copy)]
pub struct MatchStarting;
