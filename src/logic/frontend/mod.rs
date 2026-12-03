//! Front-end rules: when the title moment takes input, when the lobby intro starts and ends.
//! The presentation (clips, camera, UI) is `scene/ui/frontend`; this module only decides.
//!
//! Flow: `TitleMomentStarted` (from `logic/loading`) -> `TitleInput` context -> any key ->
//! `ContinueRequested` -> (`logic/loading` leaves Boot, `logic/state` picks `HubIntro::Cinematic`)
//! -> `HandoffStarted` -> `HandoffFinished` (or the watchdog) -> `HubIntro::Ready`.
//!
//! - `input.rs`: the title moment's "any key" context and the continue order.
//! - `intro.rs`: the lobby intro (cinematic start, finish, watchdog).
//! - `dev.rs`: `--features dev` only: environment-driven automation for captures.

#[cfg(feature = "dev")]
mod dev;
mod input;
mod intro;
#[cfg(test)]
mod tests;

use bevy::prelude::*;

/// Front-end rules.
pub fn plugin(app: &mut App) {
    app.add_plugins((input::plugin, intro::plugin));
    #[cfg(feature = "dev")]
    app.add_plugins(dev::plugin);
}
