//! Frame ordering for game systems in `Update`.

use bevy::prelude::*;

/// Every game system goes in one of these sets. They run in this order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Turn action values (already evaluated in `PreUpdate`) into intents and requests.
    Input,
    /// Game rules: movement, look, state changes.
    Logic,
    /// Things that only show the result: HUD, camera FOV, debug output.
    Presentation,
}
