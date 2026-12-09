//! Autosaves (`save.ron`): every `autosave_interval_secs` of game time while playing (pause does not count),
//! and right after each region arrival when `autosave_on_region_entry` is on, except the very first arrival of
//! a session that did not load a save: launching the game and pressing Play starts a new game, and an instant
//! autosave would overwrite the previous session's autosave before the player did anything. Both send an
//! ordinary `SaveGameRequested` for the autosave slot, so they follow the same rules and facts as a manual save.
//!
//! Known limit: a new game's interval autosave still rotates the previous session's autosave into the slot's
//! backups (`backups` in `save.ron`); a "new game / continue" choice in the menu should settle this.

use bevy::prelude::*;

use crate::events::messages::save::SaveGameRequested;
use crate::events::messages::world::RegionEntered;

use crate::sdk::save::SavePolicy;

/// Game seconds since the last autosave (or region arrival).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct AutosaveClock(pub f32);

/// What the arrival autosave needs to know about this session (see the module doc).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutosaveGate {
    /// Region arrivals this session.
    pub arrivals: u32,
    /// A save was loaded this session (set by `game.rs`).
    pub loaded: bool,
}

/// `GameState::Playing`: counts game time and orders an autosave when the interval is reached.
pub(super) fn autosave_on_interval(
    time: Res<Time<Virtual>>,
    policy: Res<SavePolicy>,
    mut clock: ResMut<AutosaveClock>,
    mut requests: MessageWriter<SaveGameRequested>,
) {
    if policy.autosave_interval_secs <= 0.0 {
        return;
    }
    clock.0 += time.delta_secs();
    if clock.0 >= policy.autosave_interval_secs {
        clock.0 = 0.0;
        requests.write(SaveGameRequested { slot: policy.autosave_slot });
    }
}

/// On `RegionEntered`: restarts the interval and, if configured, orders an autosave.
pub(super) fn autosave_on_entry(
    mut entered: MessageReader<RegionEntered>,
    policy: Res<SavePolicy>,
    mut clock: ResMut<AutosaveClock>,
    mut gate: ResMut<AutosaveGate>,
    mut requests: MessageWriter<SaveGameRequested>,
) {
    if entered.read().count() == 0 {
        return;
    }
    clock.0 = 0.0;
    gate.arrivals = gate.arrivals.saturating_add(1);
    let fresh_start = gate.arrivals == 1 && !gate.loaded;
    if policy.autosave_on_region_entry && !fresh_start {
        requests.write(SaveGameRequested { slot: policy.autosave_slot });
    }
}
