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
    Settings,
}

/// Order: show a short on-screen notification ("toast").
#[derive(Message, Debug, Clone)]
pub struct ShowNotification {
    pub text: String,
    pub seconds: f32,
}

/// Order: open a menu.
#[derive(Message, Debug, Clone, Copy)]
pub struct OpenMenu {
    pub menu: MenuId,
}

/// Order: close the top menu.
#[derive(Message, Debug, Clone, Copy)]
pub struct CloseMenu;

/// Fact: a menu is now open.
#[derive(Message, Debug, Clone, Copy)]
pub struct MenuOpened {
    pub menu: MenuId,
}

/// Fact: a menu was closed.
#[derive(Message, Debug, Clone, Copy)]
pub struct MenuClosed {
    pub menu: MenuId,
}

/// Fact: the in-game HUD was shown or hidden.
#[derive(Message, Debug, Clone, Copy)]
pub struct HudVisibilityChanged {
    pub visible: bool,
}
