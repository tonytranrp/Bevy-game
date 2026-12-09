//! Autosaves (`save.ron`): every `autosave_interval_secs` of game time while playing (pause does not count),
//! and right after each region arrival when `autosave_on_region_entry` is on. Both send an ordinary
//! `SaveGameRequested` for the autosave slot, so they follow the same rules and facts as a manual save.

use bevy::prelude::*;

use crate::events::messages::save::SaveGameRequested;
use crate::events::messages::world::RegionEntered;

use crate::sdk::save::SavePolicy;

/// Game seconds since the last autosave (or region arrival).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct AutosaveClock(pub f32);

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
    mut requests: MessageWriter<SaveGameRequested>,
) {
    if entered.read().count() == 0 {
        return;
    }
    clock.0 = 0.0;
    if policy.autosave_on_region_entry {
        requests.write(SaveGameRequested { slot: policy.autosave_slot });
    }
}
