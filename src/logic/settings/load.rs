//! Loading the settings file once at startup, synchronously, in [`LoadSettings`]: a schedule that runs before
//! the first state transition (so before `OnEnter(Boot)` builds the boot loading screen, which already reads
//! reduced motion and the graphics profile). The file is a few kilobytes; a blocking read there costs well under
//! a millisecond and avoids gating the boot screen on an async task.
//!
//! Missing file: the defaults (first run). Unreadable or unparsable file: the defaults, a `warn!`, the file kept
//! aside as `settings.ron.corrupt-<n>` (never silently overwritten) and a `SettingsFileProblem` fact. A section
//! that cannot be used: its defaults, a `warn!` and a `SettingsFileProblem` for that section.

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::state::state::StateTransition;

use crate::events::messages::settings::SettingsFileProblem;
use crate::sdk::save::storage::file::set_aside;
use crate::sdk::save::storage::{SettingsRoot, StorageError};
use crate::sdk::settings::SettingsPolicy;
use crate::sdk::settings::persist::{load_file, parse_file};

/// The one-off startup schedule that loads the settings file (see the module doc).
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoadSettings;

/// Puts [`LoadSettings`] first among the startup schedules (before the initial state transition when states exist).
pub(super) fn schedule_first(app: &mut App) {
    app.init_schedule(LoadSettings);
    let Some(mut order) = app.world_mut().get_resource_mut::<MainScheduleOrder>() else {
        return;
    };
    let before_states = order.startup_labels.iter().any(|label| (**label).eq(&StateTransition));
    if before_states {
        order.insert_startup_before(StateTransition, LoadSettings);
    } else {
        order.insert_startup_before(PreStartup, LoadSettings);
    }
}

/// Reads the file whole if it is at most `max_bytes` (`Ok(None)` when there is none).
fn read_text(path: &std::path::Path, max_bytes: u64) -> Result<Option<String>, String> {
    let size = match std::fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(error) => {
            return match StorageError::from(error) {
                StorageError::NotFound => Ok(None),
                other => Err(other.to_string()),
            };
        }
    };
    if size > max_bytes {
        return Err(format!("{size} bytes, more than the {max_bytes} allowed"));
    }
    let bytes = std::fs::read(path).map_err(|error| StorageError::from(error).to_string())?;
    String::from_utf8(bytes).map(Some).map_err(|_| "the file is not text".to_owned())
}

/// [`LoadSettings`]: reads and applies the file (see the module doc).
pub(super) fn load_settings(world: &mut World) {
    let Some(path) = world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file) else {
        info!("settings: no config folder, settings stay in memory");
        return;
    };
    let max_bytes = world.get_resource::<SettingsPolicy>().map_or(u64::MAX, |policy| policy.max_file_bytes);
    let parsed = match read_text(&path, max_bytes) {
        Ok(None) => {
            info!("settings: no file yet at {} (first run): defaults", path.display());
            return;
        }
        Ok(Some(text)) => parse_file(&text),
        Err(reason) => Err(reason),
    };
    match parsed {
        Ok(file) => {
            let report = load_file(world, file);
            info!("settings loaded from {}: {:?}", path.display(), report.applied);
            for (section, reason) in report.rejected {
                warn!("settings: section {section} not used ({reason}): its defaults stay");
                world.write_message(SettingsFileProblem { section: Some(section), reason, kept_as: None });
            }
        }
        Err(reason) => {
            let kept_as = set_aside(&path).ok().map(|aside| aside.display().to_string());
            warn!("settings file {} unusable ({reason}): defaults, file kept as {kept_as:?}", path.display());
            world.write_message(SettingsFileProblem { section: None, reason, kept_as });
        }
    }
}
