//! The one handler of `ChangeSettingRequested` ([`handle_change_setting`], which queues the orders for the
//! exclusive [`apply_setting_changes`]: a section's apply writes world resources): `key` = `<section>.<field>` of a registered
//! settings section, `value` = a RON literal of the field's type. The section parses, validates (out of range =
//! refused, never clamped) and applies it; otherwise `SettingRefused` with the reason. The file is written by
//! the debounced writer (`watch.rs`), which then sends `SettingsChanged`.

use bevy::prelude::*;

use crate::events::messages::settings::{ChangeSettingRequested, SettingRefusal, SettingRefused};
use crate::sdk::settings::SettingsRegistry;

/// Pure: splits `<section>.<field>` (both non-empty).
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('.').filter(|(section, field)| !section.is_empty() && !field.is_empty())
}

/// Orders read this frame, applied by [`apply_setting_changes`] right after.
#[derive(Resource, Debug, Default)]
pub(super) struct PendingSettingChanges(Vec<ChangeSettingRequested>);

/// The single handler of `ChangeSettingRequested`: queues the orders (a normal system, so the order has exactly
/// one `MessageReader`; applying needs the whole world, see [`apply_setting_changes`]).
pub(super) fn handle_change_setting(
    mut requests: MessageReader<ChangeSettingRequested>,
    mut pending: ResMut<PendingSettingChanges>,
) {
    pending.0.extend(requests.read().cloned());
}

/// Applies the queued orders (exclusive: a section's apply writes world resources).
pub(super) fn apply_setting_changes(world: &mut World) {
    let requests = world
        .get_resource_mut::<PendingSettingChanges>()
        .map(|mut pending| std::mem::take(&mut pending.0))
        .unwrap_or_default();
    if requests.is_empty() {
        return;
    }
    let registry = world.get_resource::<SettingsRegistry>().cloned().unwrap_or_default();
    for request in requests {
        let result = match split_key(&request.key) {
            None => Err(SettingRefusal::BadKey),
            Some((section, field)) => match registry.entry(section) {
                None => Err(SettingRefusal::UnknownSection),
                Some(entry) => (entry.set)(world, field, &request.value).map_err(SettingRefusal::Field),
            },
        };
        match result {
            Ok(()) => info!("setting {} = {}", request.key, request.value),
            Err(reason) => {
                warn!("setting {} = {} refused: {reason}", request.key, request.value);
                world.write_message(SettingRefused { key: request.key, reason });
            }
        }
    }
}
