//! Menus, HUD and notifications.

use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuId {
    /// The hub / ready screen.
    Hub,
    Loading,
    /// The loading error panel (Retry / Skip / Quit).
    LoadingError,
    Pause,
    #[expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )]
    Settings,
}

/// Order: show a short on-screen notification ("toast").
#[derive(Message, Debug, Clone)]
pub struct ShowNotification {
    pub text: String,
    pub seconds: f32,
}

/// Fact: a menu is now open.
#[derive(Message, Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct MenuOpened {
    pub menu: MenuId,
}

/// Fact: a menu was closed.
#[derive(Message, Debug, Clone, Copy)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
    )
)]
pub struct MenuClosed {
    pub menu: MenuId,
}

/// Fact: the in-game HUD was shown or hidden.
#[derive(Message, Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "fact payload with no reader yet (UI, audio, analytics later); the dev message logger prints it"
)]
pub struct HudVisibilityChanged {
    pub visible: bool,
}
