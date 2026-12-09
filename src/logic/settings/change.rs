//! The one handler of `ChangeSetting` ([`handle_change_setting`]): `key` = `<section>.<field>` of a registered
//! settings section, `value` = a RON literal of the field's type. The section parses, validates (out of range =
//! refused, never clamped) and applies it; otherwise `SettingRefused` with the reason. The file is written by
//! the debounced writer (`watch.rs`), which then sends `SettingsChanged`.

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use crate::events::messages::settings::{ChangeSetting, SettingRefusal, SettingRefused};
use crate::sdk::settings::SettingsRegistry;

/// Pure: splits `<section>.<field>` (both non-empty).
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('.').filter(|(section, field)| !section.is_empty() && !field.is_empty())
}

/// The single handler of `ChangeSetting` (exclusive: a section's apply writes world resources).
pub(super) fn handle_change_setting(world: &mut World, mut cursor: Local<MessageCursor<ChangeSetting>>) {
    let requests: Vec<ChangeSetting> =
        world.get_resource::<Messages<ChangeSetting>>().map(|messages| cursor.read(messages).cloned().collect()).unwrap_or_default();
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
