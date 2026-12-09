//! Autosaves (`save.ron`): every `autosave_interval_secs` of game time while playing (pause does not count),
//! and right after each region arrival when `autosave_on_region_entry` is on, except the very first arrival of
//! a new game (nothing happened yet, so it would only take a slot). Both send `AutosaveRequested`: the slot is
//! chosen by `slots.rs` and is never one holding another game, so a new game never destroys an older save.

use bevy::prelude::*;

use crate::events::messages::save::AutosaveRequested;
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
    mut requests: MessageWriter<AutosaveRequested>,
) {
    if policy.autosave_interval_secs <= 0.0 {
        return;
    }
    clock.0 += time.delta_secs();
    if clock.0 >= policy.autosave_interval_secs {
        clock.0 = 0.0;
        requests.write(AutosaveRequested);
    }
}

/// On `RegionEntered`: restarts the interval and, if configured, orders an autosave.
pub(super) fn autosave_on_entry(
    mut entered: MessageReader<RegionEntered>,
    policy: Res<SavePolicy>,
    mut clock: ResMut<AutosaveClock>,
    mut gate: ResMut<AutosaveGate>,
    mut requests: MessageWriter<AutosaveRequested>,
) {
    if entered.read().count() == 0 {
        return;
    }
    clock.0 = 0.0;
    gate.arrivals = gate.arrivals.saturating_add(1);
    let fresh_start = gate.arrivals == 1 && !gate.loaded;
    if policy.autosave_on_region_entry && !fresh_start {
        requests.write(AutosaveRequested);
    }
}
