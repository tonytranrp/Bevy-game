//! Debounced, crash-safe saving of the settings file.
//!
//! Every `poll_secs` (real time, so it works while paused) [`watch_settings`] composes the file text from the
//! live sections (plus the preserved unknown or newer ones). The first composition after startup is the
//! baseline (what is on disk, or the defaults). When the text differs from the baseline and has not changed for
//! `debounce_secs`, it is written on `IoTaskPool` with the crash-safe writer (tmp + sync + rename, `backups`
//! older versions); [`poll_settings_write`] then sends `SettingsChanged`, or `SettingsSaveFailed` (the next change
//! retries). Changes still waiting when the app exits are written synchronously by [`flush_on_exit`].

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{IoTaskPool, Task, block_on};

use crate::events::messages::settings::{SettingsChanged, SettingsSaveFailed};
use crate::sdk::save::storage::file::write_atomic;
use crate::sdk::save::storage::{SettingsRoot, StorageError};
use crate::sdk::settings::SettingsPolicy;
use crate::sdk::settings::persist::{PreservedSections, capture_sections, compose_file, parse_file};

/// The settings writer's state.
#[derive(Resource, Default)]
pub struct SettingsWriter {
    /// What the file holds (set by the startup load: the file's text, or the defaults on a first run; empty when
    /// the file must be rewritten, e.g. after a recovery from a backup).
    baseline: Option<String>,
    /// No writes this session (the file exists but could not be read: never overwrite what was not read).
    disabled: bool,
    /// The latest composed text and when it last changed (real seconds).
    observed: Option<(String, f64)>,
    /// Real seconds of the last poll.
    last_poll: f64,
    /// The write in flight and the text it writes.
    writing: Option<(String, Task<Result<(), StorageError>>)>,
}

impl SettingsWriter {
    /// Sets what the file holds (the startup load).
    pub fn set_baseline(&mut self, text: String) {
        self.baseline = Some(text);
    }

    /// Stops writing for this session (see `disabled`).
    pub fn disable(&mut self) {
        self.disabled = true;
    }

    /// Whether everything live is on disk and nothing is being written (tests wait for this).
    #[cfg(test)]
    pub fn is_clean(&self) -> bool {
        self.writing.is_none() && self.observed.as_ref().is_none_or(|(text, _)| Some(text) == self.baseline.as_ref())
    }
}

/// Whether `text` is a usable settings file (the writer's check before keeping the old file as a backup).
fn valid_settings(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|text| parse_file(text).is_ok())
}

/// The live file text (`None` when it cannot be composed; logged).
fn compose(world: &World) -> Option<String> {
    let preserved = world.get_resource::<PreservedSections>().cloned().unwrap_or_default();
    compose_file(&capture_sections(world), &preserved)
        .map_err(|error| error!("settings: cannot compose the file: {error}"))
        .ok()
}

/// Compares the live settings with the file and starts a write when they settled (see the module doc).
pub(super) fn watch_settings(world: &mut World) {
    let Some(now) = world.get_resource::<Time<Real>>().map(Time::elapsed_secs_f64) else { return };
    let Some(policy) = world.get_resource::<SettingsPolicy>().cloned() else { return };
    let Some(writer) = world.get_resource::<SettingsWriter>() else { return };
    if writer.disabled || (now - writer.last_poll < f64::from(policy.poll_secs) && writer.baseline.is_some()) {
        return;
    }
    let Some(text) = compose(world) else { return };
    let path = world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file);
    let Some(mut writer) = world.get_resource_mut::<SettingsWriter>() else { return };
    writer.last_poll = now;
    if writer.baseline.is_none() {
        // The startup load did not run (no config folder): the first composition is what counts as stored.
        writer.baseline = Some(text);
        return;
    }
    let changed_at = match &writer.observed {
        Some((observed, at)) if *observed == text => *at,
        _ => {
            writer.observed = Some((text.clone(), now));
            now
        }
    };
    let settled = now - changed_at >= f64::from(policy.debounce_secs);
    if writer.writing.is_some() || !settled || writer.baseline.as_ref() == Some(&text) {
        return;
    }
    let Some(path) = path else { return };
    let bytes = text.clone().into_bytes();
    let (max_bytes, backups) = (policy.max_file_bytes, policy.backups);
    let task = IoTaskPool::get().spawn(async move { write_atomic(&path, &bytes, valid_settings, max_bytes, backups) });
    writer.writing = Some((text, task));
}

/// Reports a finished write.
pub(super) fn poll_settings_write(
    mut writer: ResMut<SettingsWriter>,
    mut changed: MessageWriter<SettingsChanged>,
    mut failed: MessageWriter<SettingsSaveFailed>,
) {
    let Some((_, task)) = writer.writing.as_mut() else { return };
    let Some(result) = check_ready(task) else { return };
    let Some((text, _)) = writer.writing.take() else { return };
    match result {
        Ok(()) => {
            info!("settings saved");
            writer.baseline = Some(text);
            changed.write(SettingsChanged);
        }
        Err(reason) => {
            warn!("settings could not be saved: {reason}");
            // Retry only after the next change (no write loop on a full or read-only disk).
            writer.baseline = Some(text);
            failed.write(SettingsSaveFailed { reason });
        }
    }
}

/// `Last`, in `OnAppExitSystems` (after the window's exit systems): on `AppExit`, writes changes that are still
/// waiting (synchronously: the app is about to close).
pub(super) fn flush_on_exit(world: &mut World, mut exits: Local<MessageCursor<AppExit>>) {
    let exiting = world.get_resource::<Messages<AppExit>>().is_some_and(|messages| exits.read(messages).count() > 0);
    if !exiting {
        return;
    }
    // A debounced write still running targets the same temporary file: let it finish first.
    let in_flight = world
        .get_resource_mut::<SettingsWriter>()
        .and_then(|mut writer| if writer.disabled { None } else { writer.writing.take() });
    if let Some((text, task)) = in_flight {
        match block_on(task) {
            Ok(()) => {
                if let Some(mut writer) = world.get_resource_mut::<SettingsWriter>() {
                    writer.baseline = Some(text);
                }
            }
            Err(reason) => warn!("settings could not be saved: {reason}"),
        }
    }
    if world.get_resource::<SettingsWriter>().is_none_or(|writer| writer.disabled) {
        return;
    }
    let (Some(text), Some(path), Some(policy)) = (
        compose(world),
        world.get_resource::<SettingsRoot>().and_then(SettingsRoot::file),
        world.get_resource::<SettingsPolicy>().cloned(),
    ) else {
        return;
    };
    let baseline = world.get_resource::<SettingsWriter>().and_then(|writer| writer.baseline.clone());
    if baseline.is_none() || baseline.as_ref() == Some(&text) {
        return;
    }
    match write_atomic(&path, text.as_bytes(), valid_settings, policy.max_file_bytes, policy.backups) {
        Ok(()) => info!("settings saved on exit"),
        Err(reason) => warn!("settings could not be saved on exit: {reason}"),
    }
}
