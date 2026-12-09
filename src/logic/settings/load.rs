//! Loading the settings file once at startup, synchronously, in [`LoadSettings`]: a schedule that runs before
//! the first state transition (so before `OnEnter(Boot)` builds the boot loading screen, which already reads
//! reduced motion and the graphics profile). The file is a few kilobytes; a blocking read there costs well under
//! a millisecond and avoids gating the boot screen on an async task.
//!
//! Missing file: the defaults (first run). Damaged file (unparsable, too large, not text): kept aside as
//! `settings.ron.corrupt-<n>` (never silently overwritten), a `warn!`, a `SettingsFileProblem` fact, then the newest
//! good backup (`settings.ron.bak<k>`, rewritten as the main file after the debounce) or the defaults. A file that
//! exists but cannot be read (locked, no permission): the defaults and NO writes this session, so it is never
//! replaced unread. A section that cannot be used: its defaults, a `warn!` and a `SettingsFileProblem` for it.
//!
//! The writer's baseline is the file's text, so a change made before the first poll is still written, and a
//! setting applied later through an order (the graphics profile) does not cause a needless write.

use std::path::Path;

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::state::state::StateTransition;

use crate::events::messages::settings::SettingsFileProblem;
use crate::sdk::save::storage::file::{backup_path, set_aside};
use crate::sdk::save::storage::{SettingsRoot, StorageError};
use crate::sdk::settings::SettingsPolicy;
use crate::sdk::settings::persist::{
    PreservedSections, SettingsFile, capture_sections, compose_file, file_text, load_file, parse_file,
};

use super::watch::SettingsWriter;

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

/// What reading the settings file found.
enum Read {
    /// No file (first run).
    Missing,
    /// The file exists but could not be read (locked, no permission): it must not be touched.
    Unreadable(String),
    /// Too large or not text.
    Damaged(String),
    /// The file's text.
    Text(String),
}

/// Reads the file whole if it is at most `max_bytes`.
fn read_text(path: &Path, max_bytes: u64) -> Read {
    let size = match std::fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(error) => {
            return match StorageError::from(error) {
                StorageError::NotFound => Read::Missing,
                other => Read::Unreadable(other.to_string()),
            };
        }
    };
    if size > max_bytes {
        return Read::Damaged(format!("{size} bytes, more than the {max_bytes} allowed"));
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            String::from_utf8(bytes).map_or_else(|_| Read::Damaged("the file is not text".to_owned()), Read::Text)
        }
        Err(error) => Read::Unreadable(StorageError::from(error).to_string()),
    }
}

/// [`LoadSettings`]: reads and applies the file (see the module doc), and tells the writer what is stored.
pub(super) fn load_settings(world: &mut World) {
    let Some(path) = world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file) else {
        info!("settings: no config folder, settings stay in memory");
        return;
    };
    let policy = world.get_resource::<SettingsPolicy>().cloned();
    let max_bytes = policy.as_ref().map_or(u64::MAX, |policy| policy.max_file_bytes);
    let backups = policy.as_ref().map_or(0, |policy| policy.backups);
    let baseline = match read_text(&path, max_bytes) {
        Read::Missing => {
            info!("settings: no file yet at {} (first run): defaults", path.display());
            compose_live(world)
        }
        Read::Unreadable(reason) => {
            warn!("settings file {} cannot be read ({reason}): defaults, and no writes this session", path.display());
            world.write_message(SettingsFileProblem { section: None, reason, kept_as: None });
            if let Some(mut writer) = world.get_resource_mut::<SettingsWriter>() {
                writer.disable();
            }
            return;
        }
        Read::Text(text) => match parse_file(&text) {
            Ok(file) => apply(world, &path, file),
            Err(reason) => recover(world, &path, reason, max_bytes, backups),
        },
        Read::Damaged(reason) => recover(world, &path, reason, max_bytes, backups),
    };
    if let (Some(text), Some(mut writer)) = (baseline, world.get_resource_mut::<SettingsWriter>()) {
        writer.set_baseline(text);
    }
}

/// Applies a parsed file; returns its text as the writer's baseline.
fn apply(world: &mut World, path: &Path, file: SettingsFile) -> Option<String> {
    let baseline = file_text(&file).ok();
    let report = load_file(world, file);
    info!("settings loaded from {}: {:?}", path.display(), report.applied);
    for (section, reason) in report.rejected {
        warn!("settings: section {section} not used ({reason}): its defaults stay");
        world.write_message(SettingsFileProblem { section: Some(section), reason, kept_as: None });
    }
    baseline
}

/// The main file is damaged: keep it aside, use the newest good backup (rewritten as the main file soon), else the
/// defaults.
fn recover(world: &mut World, path: &Path, reason: String, max_bytes: u64, backups: u32) -> Option<String> {
    let kept_as = set_aside(path).ok().map(|aside| aside.display().to_string());
    warn!("settings file {} unusable ({reason}): kept as {kept_as:?}", path.display());
    world.write_message(SettingsFileProblem { section: None, reason, kept_as });
    for k in 1..=backups {
        let backup = backup_path(path, k);
        if let Read::Text(text) = read_text(&backup, max_bytes)
            && let Ok(file) = parse_file(&text)
        {
            info!("settings restored from {}", backup.display());
            apply(world, path, file);
            // Empty baseline: the restored settings are written back as the main file after the debounce.
            return Some(String::new());
        }
    }
    compose_live(world)
}

/// The live settings as file text (the defaults when nothing was loaded).
fn compose_live(world: &World) -> Option<String> {
    let preserved = world.get_resource::<PreservedSections>().cloned().unwrap_or_default();
    compose_file(&capture_sections(world), &preserved).ok()
}
