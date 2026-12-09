//! `--features dev` only: settings runtime checks across real process restarts (files under `SENTINEL_DATA_DIR`).
//!
//! - `SENTINEL_CHANGE_SETTING=<section.field>=<ron value>`: sends that `ChangeSettingRequested` once on the first frame
//!   (e.g. `camera.fov_deg=75.0`).
//! - Every run logs the loaded settings once ("dev settings: ...") and each `SettingsChanged`, so two runs can be
//!   compared.

use bevy::prelude::*;

use crate::events::messages::settings::{ChangeSettingRequested, SettingsChanged};
use crate::sdk::settings::persist::capture_sections;

const CHANGE: &str = "SENTINEL_CHANGE_SETTING";

/// The change asked for by the environment (sent once).
#[derive(Resource, Debug, Default)]
struct DevSettingChange(Option<ChangeSettingRequested>);

pub(super) fn plugin(app: &mut App) {
    let change = std::env::var(CHANGE).ok().and_then(|text| {
        let (key, value) = text.split_once('=')?;
        Some(ChangeSettingRequested { key: key.trim().to_owned(), value: value.trim().to_owned() })
    });
    if let Some(change) = &change {
        info!("dev settings: will send {change:?}");
    }
    app.insert_resource(DevSettingChange(change)).add_systems(Update, (send_change, log_settings));
}

fn send_change(mut pending: ResMut<DevSettingChange>, mut changes: MessageWriter<ChangeSettingRequested>) {
    if let Some(change) = pending.0.take() {
        changes.write(change);
    }
}

/// Logs the live sections on the first frame and after each save.
fn log_settings(
    world: &mut World,
    mut logged_start: Local<bool>,
    mut cursor: Local<bevy::ecs::message::MessageCursor<SettingsChanged>>,
) {
    let saved =
        world.get_resource::<Messages<SettingsChanged>>().is_some_and(|messages| cursor.read(messages).count() > 0);
    if *logged_start && !saved {
        return;
    }
    let when = if *logged_start { "saved" } else { "at start" };
    *logged_start = true;
    for (key, (version, text)) in capture_sections(world) {
        info!("dev settings ({when}): {key} v{version} = {text}");
    }
}
