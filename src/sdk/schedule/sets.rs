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

/// World rules, inside `GameSet::Logic`, in this order: the clock first (sun and tide read it), then weather
/// (energy reads rain, cloud and wind), energy (power-on facts), chemistry, and travel last (unlocks react to
/// this frame's power-on facts; travel orders change state at the end of the frame).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorldSet {
    /// World clock, day phases, sun position.
    Clock,
    /// Weather state machine, blend values, wind.
    Weather,
    /// Energy sites: repair, power on, output.
    Energy,
    /// Gathering, refining, node respawns, inventory.
    Chemistry,
    /// Unlocks, region travel, local teleports.
    Travel,
}
